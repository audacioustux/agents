//! The state folder on the laptop: one JSON file per job, the main alarm's two commits per
//! project, and cached `/usage` readings. Every write goes to a temporary file and is renamed
//! into place, so a crash never leaves half a file and a restart picks up where it stopped.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, Result};

use crate::job::Job;

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn job_path(&self, id: &str) -> PathBuf {
        self.root.join("jobs").join(format!("{id}.json"))
    }

    pub fn jobs(&self) -> Result<Vec<Job>> {
        let dir = self.root.join("jobs");
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", dir.display())),
        };
        let mut jobs = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.extension().is_some_and(|x| x == "json") {
                let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
                jobs.push(serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?);
            }
        }
        jobs.sort_by(|a: &Job, b: &Job| a.id.cmp(&b.id));
        Ok(jobs)
    }

    pub fn job(&self, id: &str) -> Result<Option<Job>> {
        match fs::read_to_string(self.job_path(id)) {
            Ok(text) => Ok(Some(serde_json::from_str(&text).with_context(|| format!("parsing job {id}"))?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading job {id}")),
        }
    }

    pub fn save_job(&self, job: &Job) -> Result<()> {
        let mut text = serde_json::to_string_pretty(job)?;
        text.push('\n');
        write_atomic(&self.job_path(&job.id), &text)
    }

    /// A small text value (`main/optics.gated`), trimmed; `None` when it was never written.
    pub fn value(&self, name: &str) -> Result<Option<String>> {
        match fs::read_to_string(self.root.join(name)) {
            Ok(t) => Ok(Some(t.trim().to_owned()).filter(|t| !t.is_empty())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading {name}")),
        }
    }

    pub fn set_value(&self, name: &str, value: &str) -> Result<()> {
        write_atomic(&self.root.join(name), &format!("{value}\n"))
    }

    /// A cached reading younger than `max_age`, if there is one.
    pub fn fresh(&self, name: &str, max_age: Duration) -> Result<Option<String>> {
        let path = self.root.join(name);
        let Ok(meta) = fs::metadata(&path) else { return Ok(None) };
        let age = meta.modified()?.elapsed().unwrap_or(Duration::MAX);
        if age > max_age {
            return Ok(None);
        }
        Ok(Some(fs::read_to_string(&path)?))
    }
}

/// Write `text` to `path` through a temporary file in the same directory.
pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let dir = path.parent().context("a state file has a parent directory")?;
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.{stamp}.tmp", std::process::id()));
    let mut f = fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    fs::rename(&tmp, path).with_context(|| format!("moving {} into place", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::Event;

    #[test]
    fn jobs_and_values_survive_a_reopen() {
        let dir = tempfile::tempdir().expect("tempdir");
        let s = Store::new(dir.path().to_path_buf());
        assert_eq!(s.jobs().expect("empty"), Vec::new());
        let mut j = Job::new("o1-x".into(), "optics".into(), 1);
        j.apply(&Event::Dispatch, 3, 1).expect("allowed");
        s.save_job(&j).expect("saved");
        s.set_value("main/optics.gated", "abc").expect("saved");

        let again = Store::new(dir.path().to_path_buf());
        assert_eq!(again.jobs().expect("read"), vec![j.clone()]);
        assert_eq!(again.job("o1-x").expect("read"), Some(j));
        assert_eq!(again.value("main/optics.gated").expect("read").as_deref(), Some("abc"));
        assert_eq!(again.value("main/none").expect("read"), None);
        let leftovers: Vec<_> = fs::read_dir(dir.path().join("jobs")).expect("dir").collect();
        assert_eq!(leftovers.len(), 1, "no temporary file is left behind");
    }

    #[test]
    fn a_stale_reading_is_not_fresh() {
        let dir = tempfile::tempdir().expect("tempdir");
        let s = Store::new(dir.path().to_path_buf());
        s.set_value("quota/f6.txt", "Current session: 1% used").expect("saved");
        assert!(s.fresh("quota/f6.txt", Duration::from_secs(60)).expect("read").is_some());
        assert!(s.fresh("quota/f6.txt", Duration::ZERO).expect("read").is_none());
    }
}
