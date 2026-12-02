//! Paths and helpers every system shares.

use std::fs::{DirBuilder, File, Permissions};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

use anyhow::{Context, Result};

use crate::bus::{self, Owned, Port, Stamped};
use crate::config::Config;
use crate::host::{JobEnv, RelayEnv, Selectors};
use crate::os::{Doorbell, Role};
use crate::world::World;

#[derive(Debug)]
pub struct Ctx {
    pub cfg: Config,
    /// `--json`: commands answer with one JSON value.
    pub json: bool,
    pub cfg_path: PathBuf,
    /// `$XDG_STATE_HOME/relay/<name>`: the bus, job records, locks.
    pub state: PathBuf,
    pub bus: PathBuf,
    pub jobs: PathBuf,
    /// `$XDG_DATA_HOME/relay/<name>/clones`: one private clone per build job.
    pub clones: PathBuf,
    /// `$XDG_DATA_HOME/relay/<name>/caches`: the sessions' own `sandbox.caches`.
    pub caches: PathBuf,
    /// `$XDG_DATA_HOME/relay/<name>/copies-for-sessions`: idle copies of the linked caches, each a private
    /// cache, that a session takes into its clone ([`crate::sandbox::farm`]).
    pub session_copies: PathBuf,
    /// `$XDG_DATA_HOME/relay/<name>/probes`: one directory per running `relay probe`, `<pid>-<start>`, holding
    /// its clone and the rest of what it makes: apart from the clones, so no job's name can be taken for
    /// a probe's, and gc removes one once no process is both.
    pub probes: PathBuf,
    /// `$XDG_STATE_HOME/relay/<name>/copies-for-checks`: the same for checks, beside the directory a check
    /// runs in. Named apart, so the two pools are never one directory, even with the data and state
    /// directories one.
    pub check_copies: PathBuf,
    /// `$XDG_DATA_HOME/relay/<name>/scratch`: one directory per job, on disk, that is its `/tmp`.
    pub scratch: PathBuf,
    /// Everything relay keeps for every project, hidden from sessions.
    pub state_root: PathBuf,
    pub data_root: PathBuf,
    /// When the repository is a linked worktree, its git directory and the
    /// main repository's, which its `.git` file and a clone's alternates name.
    pub git_dirs: Vec<PathBuf>,
    /// `state` belongs to `cfg.repo`: a `Ctx` cannot be made without it, so no command reaches a
    /// project directory another checkout of the same `name` owns.
    _claim: Claim,
}

/// The file in a project's state directory naming the repository it belongs to.
const REPO_FILE: &str = "repo";

/// Proof that a project's state directory belongs to one repository. The state directory is
/// found by `name` alone, so two checkouts with one `name` would otherwise share a queue, and a
/// dispatcher started in one would run the other's jobs from its own repository. The first
/// command claims the directory by recording the repository's root in [`REPO_FILE`]; every later
/// one must be in that repository. Only [`Claim::take`] makes one, and [`Ctx`] holds one.
#[derive(Debug)]
struct Claim(());

impl Claim {
    /// Claims `state` (which exists, owner-only) for `repo` (canonical), or refuses because another
    /// repository has. A record already there is only read, so a full or read-only state file system
    /// still opens for its own repository. A directory from before claims were recorded is claimed
    /// by the first command that opens it; two first commands racing: one records, the other reads it.
    fn take(state: &Path, repo: &Path) -> Result<Self> {
        let file = state.join(REPO_FILE);
        match Self::read(&file) {
            Ok(recorded) => return Self::check(state, repo, &file, &recorded),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
        }
        match Self::publish(state, repo, &file) {
            Ok(()) => Ok(Self(())),
            // Another command recorded one first: it is the record.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let recorded = Self::read(&file).with_context(|| format!("reading {}", file.display()))?;
                Self::check(state, repo, &file, &recorded)
            }
            Err(e) => Err(e).with_context(|| format!("recording the repository in {}", file.display())),
        }
    }

    /// The record, read without following a link: it is relay's own file, never a pointer elsewhere.
    fn read(file: &Path) -> std::io::Result<Vec<u8>> {
        let mut recorded = Vec::new();
        std::io::Read::read_to_end(
            &mut std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits().cast_signed())
                .open(file)?,
            &mut recorded,
        )?;
        Ok(recorded)
    }

    /// Records `repo` at `file`: written aside, then linked into place, so the record appears whole
    /// or not at all, and a link never replaces one that is there (`AlreadyExists`).
    fn publish(state: &Path, repo: &Path, file: &Path) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::ffi::OsStrExt;
        let mut line = repo.as_os_str().as_bytes().to_vec();
        line.push(b'\n');
        let tmp = state.join(format!("{REPO_FILE}.{}.tmp", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let written = (|| {
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
            f.write_all(&line)?;
            f.sync_all()?;
            std::fs::hard_link(&tmp, file)
        })();
        let _ = std::fs::remove_file(&tmp);
        written
    }

    /// The claim when `recorded` names `repo`, else the refusal naming both.
    fn check(state: &Path, repo: &Path, file: &Path, recorded: &[u8]) -> Result<Self> {
        use std::os::unix::ffi::OsStrExt;
        let recorded = recorded.strip_suffix(b"\n").unwrap_or(recorded);
        let recorded = Path::new(std::ffi::OsStr::from_bytes(recorded));
        anyhow::ensure!(
            recorded == repo,
            "the state directory {} belongs to the repository {}, not {}: give this project another \
             `name` in its relay.toml (if that repository moved here, remove {})",
            state.display(),
            recorded.display(),
            repo.display(),
            file.display()
        );
        Ok(Self(()))
    }
}

/// A linked worktree's git directories outside it (none for an ordinary checkout).
fn git_dirs(repo: &Path) -> Vec<PathBuf> {
    let out = Ctx::git(repo).args(["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"]).output();
    let text = out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let mut dirs: Vec<PathBuf> =
        text.unwrap_or_default().lines().map(PathBuf::from).filter(|d| !d.starts_with(repo)).collect();
    dirs.dedup();
    dirs
}

#[allow(clippy::disallowed_methods, reason = "which state root is the caller's choice; children are told it")]
fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| crate::accounts::home().join(fallback))
}

/// `$XDG_STATE_HOME/relay`: every project's state directory, by name.
pub fn state_root() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("relay")
}

/// `$XDG_DATA_HOME/relay`: every project's clones, caches and scratch, by name.
pub fn data_root() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("relay")
}

/// Every project's state directory under `root`: each one with a bus. A listing that fails is
/// none; for a reader that must tell the two apart, [`try_project_dirs`].
pub fn project_dirs(root: &Path) -> impl Iterator<Item = PathBuf> {
    try_project_dirs(root).unwrap_or_default().into_iter()
}

/// As [`project_dirs`], failing when `root` cannot be listed; a `root` that does not exist yet
/// holds no projects. A directory whose bus cannot be looked at is listed, for its reader to fail on.
pub fn try_project_dirs(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut dirs = Vec::new();
    for entry in entries {
        let d = entry?.path();
        // An entry without a bus is no project; one whose bus cannot even be looked at (no search
        // permission) is, and its reader is the one to say it cannot be read.
        let project = match std::fs::metadata(d.join("bus")) {
            Ok(m) => m.is_dir(),
            Err(e) => !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory),
        };
        if project {
            dirs.push(d);
        }
    }
    Ok(dirs)
}

/// The other projects on a machine as one reader found them: the folds it read, and the name of
/// each project it could not read. The two travel together ([`Neighbours::seen`]), so nothing that
/// counts across projects can take the folds and lose the fact that some are missing.
#[derive(Debug, Default)]
pub struct Neighbours {
    worlds: Vec<World>,
    unreadable: Vec<String>,
}

/// [`Neighbours`] by reference, for whoever judges with them: every fold read, and every project
/// that could not be.
#[derive(Debug, Default)]
pub struct Others<'a> {
    pub worlds: Vec<&'a World>,
    /// The projects whose state could not be read, by name.
    pub unreadable: Vec<String>,
}

impl Neighbours {
    /// Every project under `root` but the one whose state is `own`. A root that cannot be listed
    /// is itself unreadable: there may be projects under it.
    pub fn read(root: &Path, own: &Path) -> Self {
        let mut n = Self::default();
        let Ok(mut dirs) = try_project_dirs(root) else {
            n.unreadable.push(format!("any under {}", root.display()));
            return n;
        };
        dirs.retain(|d| d != own);
        dirs.sort();
        for d in dirs {
            match World::peek(&d.join("bus"), &d.join("world.json")) {
                Ok(world) => n.worlds.push(world),
                Err(_) => {
                    n.unreadable.push(d.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned()));
                }
            }
        }
        n
    }

    /// The folds that could be read.
    pub fn iter(&self) -> std::slice::Iter<'_, World> {
        self.worlds.iter()
    }

    /// Both, for a judgment across projects.
    pub fn seen(&self) -> Others<'_> {
        Others { worlds: self.worlds.iter().collect(), unreadable: self.unreadable.clone() }
    }
}

/// Every project's event directories under `root`, for a doorbell.
pub fn buses_in(root: &Path) -> Vec<PathBuf> {
    project_dirs(root).flat_map(|d| [d.join("bus"), d.join("bus/session")]).filter(|d| d.is_dir()).collect()
}

/// A job's stream log in the jobs directory `jobs`, where it is now: the plain
/// file while it is written, else the gzip gc made of it.
pub fn log_in(jobs: &Path, job: &str, ext: &str) -> PathBuf {
    let plain = jobs.join(format!("{job}.{ext}"));
    let gz = jobs.join(format!("{job}.{ext}.gz"));
    if !plain.exists() && gz.exists() { gz } else { plain }
}

impl Ctx {
    pub fn new(cfg: Config, cfg_path: PathBuf, json: bool) -> Result<Self> {
        let state_root = state_root();
        let data_root = data_root();
        let state = state_root.join(&cfg.name);
        let data = data_root.join(&cfg.name);
        // Briefs, answers and resume messages are private: owner-only from the project directory down.
        let private = |d: &Path| -> Result<()> {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(d)
                .with_context(|| format!("creating {}", d.display()))?;
            Ok(std::fs::set_permissions(d, Permissions::from_mode(0o700))?)
        };
        // The state directory is claimed before anything else of the project's is touched.
        private(&state)?;
        let claim = Claim::take(&state, &cfg.repo)?;
        private(&data)?;
        let ctx = Self {
            bus: state.join("bus"),
            jobs: state.join("jobs"),
            clones: data.join("clones"),
            caches: data.join("caches"),
            session_copies: data.join("copies-for-sessions"),
            probes: data.join("probes"),
            check_copies: state.join("copies-for-checks"),
            scratch: data.join("scratch"),
            git_dirs: git_dirs(&cfg.repo),
            state,
            state_root,
            data_root,
            cfg,
            cfg_path,
            json,
            _claim: claim,
        };
        for d in [&ctx.bus, &ctx.bus.join("session"), &ctx.jobs] {
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(d)
                .with_context(|| format!("creating {}", d.display()))?;
        }
        Ok(ctx)
    }

    /// Held while a command checks a job's state and records a change to it,
    /// so two commands cannot both act on one snapshot (two adds of one name,
    /// a clean racing a resume, a dispatch racing either).
    pub fn jobs_lock(&self) -> Result<Role> {
        Role::take(&self.state.join("jobs.lock"))
    }

    /// Answers the caller: `value` with `--json`, else `text`.
    pub fn reply(&self, value: &serde_json::Value, text: &str) -> Result<()> {
        crate::reply::reply(self.json, value, text)
    }

    pub fn port<E: Owned>(&self, source: &E::Source) -> Port<E> {
        Port::new(&self.bus, source)
    }

    pub fn events(&self) -> Result<Vec<Stamped>> {
        bus::read_all(&self.bus)
    }

    pub fn world(&self) -> Result<World> {
        World::load(&self.bus, &self.state.join("world.json"))
    }

    /// The other projects on this machine, as their own folds say: every
    /// directory under `state_root` with a bus, other than ours. Their
    /// checkpoints are theirs, so they are read, never written. One that
    /// cannot be read is not left out in silence: it is named
    /// ([`Neighbours::seen`]), since whatever counts the machine's jobs
    /// has then not counted them all.
    pub fn neighbours(&self) -> Neighbours {
        Neighbours::read(&self.state_root, &self.state)
    }

    /// Every project's event directories, for a doorbell.
    pub fn buses(&self) -> Vec<PathBuf> {
        buses_in(&self.state_root)
    }

    /// Rings on any project's events.
    pub fn doorbell(&self) -> Result<Doorbell> {
        Doorbell::watch(&self.buses())
    }

    pub fn job_file(&self, job: &str, ext: &str) -> PathBuf {
        self.jobs.join(format!("{job}.{ext}"))
    }

    /// A job's stream log (`log.ndjson`, `check.ndjson`) where it is now: the
    /// plain file while it is written, else the gzip gc made of it.
    pub fn job_log(&self, job: &str, ext: &str) -> PathBuf {
        log_in(&self.jobs, job, ext)
    }

    /// Every file of a job's stream log, oldest first: the gzip of earlier runs (gc's, or a resumed
    /// job's), then the plain file of the current run; each only if it exists.
    pub fn job_logs(&self, job: &str, ext: &str) -> Vec<PathBuf> {
        [format!("{ext}.gz"), ext.to_owned()].iter().map(|e| self.job_file(job, e)).filter(|p| p.exists()).collect()
    }

    /// A job's log as text, whether gc gzipped (all or part of) it or not: the
    /// compressed part first, then what was written since.
    pub fn read_job_log(&self, job: &str, ext: &str) -> String {
        let mut text = Vec::new();
        let gz = self.job_file(job, &format!("{ext}.gz"));
        if gz.exists() {
            let out = Command::new("gzip").arg("-dc").arg(&gz).stderr(Stdio::null()).output();
            text.extend(out.ok().filter(|o| o.status.success()).map(|o| o.stdout).unwrap_or_default());
        }
        text.extend(std::fs::read(self.job_file(job, ext)).unwrap_or_default());
        String::from_utf8_lossy(&text).into_owned()
    }

    /// The job's session store, for harnesses that keep sessions with the task. Mounted writable in
    /// the sandbox, so it is the session's: relay never writes in it.
    pub fn job_scratch(&self, job: &str) -> PathBuf {
        self.jobs.join(format!("{job}.d"))
    }

    /// The job's inbox: what relay writes for its session or beside it (a prompt file, a check's output,
    /// a scratch git index), a [`crate::hostdir::HostDir`] the session sees read-only at most.
    pub fn job_inbox(&self, job: &str) -> PathBuf {
        self.jobs.join(format!("{job}.in"))
    }

    /// The job's `/tmp`: a directory on disk (never RAM), bound there in its sandbox. It is counted in
    /// the job's disk use and emptied by gc with the clone's build outputs.
    pub fn job_tmp(&self, job: &str) -> PathBuf {
        self.scratch.join(job)
    }

    /// Removes everything a job left under its name: each `<job>.*` file in the jobs directory (prompt,
    /// logs, results, decision requests, the scratch directory `<job>.d`) and its `/tmp`. Job names hold no
    /// dots, so the `<job>.` prefix is exactly this job's. Used when a name is cleaned away and when it is
    /// added again: a new job never inherits, or appends to, a file of the one that held the name before.
    pub fn wipe_job_files(&self, job: &str) -> Result<()> {
        let prefix = format!("{job}.");
        let gone = |r: std::io::Result<()>| {
            r.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        };
        for entry in std::fs::read_dir(&self.jobs).with_context(|| format!("reading {}", self.jobs.display()))? {
            let entry = entry?;
            if !entry.file_name().to_string_lossy().starts_with(&prefix) {
                continue;
            }
            let path = entry.path();
            let removed = if entry.file_type()?.is_dir() {
                crate::hostdir::remove_tree(&path)
            } else {
                std::fs::remove_file(&path)
            };
            gone(removed).with_context(|| format!("removing {}", path.display()))?;
        }
        let tmp = self.job_tmp(job);
        gone(crate::hostdir::remove_tree(&tmp)).with_context(|| format!("removing {}", tmp.display()))
    }

    /// Writes a file readable by its owner only, replacing what was there.
    pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("opening {}", path.display()))?;
        std::io::Write::write_all(&mut file, bytes).with_context(|| format!("writing {}", path.display()))
    }

    /// Opens a log for appending, readable by its owner only.
    pub fn append_private(path: &Path) -> Result<File> {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("opening {}", path.display()))
    }

    /// This binary, re-run with the same config, as a detached background
    /// process in its own process group, so a closing terminal does not take it.
    pub fn spawn_self(&self, args: &[&str], log: &Path) -> Result<u32> {
        let child = self.spawn(args, log, Stdio::null())?;
        let pid = child.id();
        self.reap(child);
        Ok(pid)
    }

    /// As `spawn_self`, held at a gate: the child's stdin, which it reads to
    /// its end (`wait_for_gate`) before it starts. Dropping the gate opens it,
    /// so the spawner can first record what the child will need, its pid included.
    pub fn spawn_gated(&self, args: &[&str], log: &Path) -> Result<(u32, ChildStdin)> {
        let mut child = self.spawn(args, log, Stdio::piped())?;
        let gate = child.stdin.take().context("the gate pipe")?;
        let pid = child.id();
        self.reap(child);
        Ok((pid, gate))
    }

    /// The environment relay's own children run in ([`RelayEnv`]): never the caller's, and with this
    /// relay's home, state and data roots and policy whatever `session.env` says.
    pub fn relay_env(&self) -> RelayEnv {
        RelayEnv::new(&self.cfg, self.selectors())
    }

    /// Which relay this is: the config it serves (as `--config` names it to every child) and its roots.
    pub fn selectors(&self) -> Selectors<'_> {
        Selectors { config: &self.cfg_path, state_root: &self.state_root, data_root: &self.data_root }
    }

    /// The environment a session starts from ([`JobEnv`]): never the caller's, `session.env` over it.
    pub fn job_env(&self) -> JobEnv {
        JobEnv::new(&self.cfg, &self.state_root, &self.data_root)
    }

    fn spawn(&self, args: &[&str], log: &Path, stdin: Stdio) -> Result<Child> {
        self.spawn_in(&self.relay_env(), args, log, stdin)
    }

    /// The one way relay starts itself: in `env`, with nothing of the caller's.
    fn spawn_in(&self, env: &RelayEnv, args: &[&str], log: &Path, stdin: Stdio) -> Result<Child> {
        let out = Self::append_private(log)?;
        env.command(crate::os::own_binary()?)
            .arg("--config")
            .arg(self.selectors().config)
            .args(args)
            .stdin(stdin)
            .stdout(out.try_clone()?)
            .stderr(out)
            .current_dir(&self.cfg.repo)
            .process_group(0)
            .spawn()
            .with_context(|| format!("starting relay {}", args.join(" ")))
    }

    /// Reaps `child` when it exits, so a long-lived dispatcher leaves no
    /// zombies, and rings the bus doorbell: a runner killed outright reports
    /// nothing, so its exit is the only news that it has gone.
    fn reap(&self, mut child: Child) {
        let bell = self.bus.join(".exited");
        std::thread::spawn(move || {
            #[allow(
                clippy::disallowed_methods,
                reason = "relay started it detached and never waits on its answer: reaped so it leaves no zombie"
            )]
            let _ = child.wait();
            let _ = std::fs::write(bell, "");
        });
    }

    /// Makes sure the dispatcher is awake. If one already runs, the new one
    /// fails to take the lock and exits; the running one hears the change
    /// through its inotify watch.
    pub fn wait_for_gate() {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    }

    pub fn wake_dispatch(&self) -> Result<()> {
        self.wake_dispatch_under(&self.cfg)
    }

    /// As [`Ctx::wake_dispatch`], in the environment `cfg` makes: a dispatcher handing over to one
    /// that reads an edited config gives it that config's environment, not its own.
    pub fn wake_dispatch_under(&self, cfg: &Config) -> Result<()> {
        let env = RelayEnv::new(cfg, self.selectors());
        let child = self.spawn_in(&env, &["dispatch", "serve"], &self.state.join("dispatch.log"), Stdio::null())?;
        self.reap(child);
        Ok(())
    }

    /// The repository's `HEAD` commit when its working tree is clean: then
    /// the commit names exactly what a read-only session reads.
    pub fn clean_head(repo: &Path) -> Option<String> {
        let out = |args: &[&str]| {
            let o = Self::git(repo).args(args).stderr(Stdio::null()).output().ok()?;
            o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        };
        out(&["status", "--porcelain"])?.is_empty().then(|| out(&["rev-parse", "HEAD"])).flatten()
    }

    pub fn git(dir: &Path) -> Command {
        let mut c = Command::new("git");
        c.arg("-C").arg(dir);
        c
    }

    /// As [`Ctx::git`], for a repository a session could write: its own configuration cannot name a
    /// program for git to run on the host through a file system monitor, hooks, or a filter driver
    /// (`git add` runs one for a `.gitattributes` line). Every `filter.*` key in effect is emptied, the
    /// user's global configuration included (so git-lfs does not run either). Diff drivers
    /// (`diff.external`, textconv) are not neutralised here: a caller that shows a diff passes
    /// `--no-ext-diff --no-textconv`.
    ///
    /// It takes a [`SessionRepo`], and a [`SessionRepo`] gives git to nothing else: holding a session's
    /// repository is what makes this the only way to run git in it.
    pub fn git_untrusted(repo: &SessionRepo) -> Command {
        let dir = repo.path();
        let mut c = Self::git(dir);
        c.args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null"]).env("GIT_CONFIG_NOSYSTEM", "1");
        // Every filter the repository's configuration defines is emptied (an empty command is no filter),
        // whatever its name; reading configuration runs nothing.
        let names = Self::git(dir)
            .args(["config", "--name-only", "--null", "--get-regexp", r"^filter\..*\.(clean|smudge|process|required)$"])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        for key in names.split('\0').filter(|k| !k.is_empty()) {
            let off = if key.ends_with(".required") { "false" } else { "" };
            c.arg("-c").arg(format!("{key}={off}"));
        }
        c
    }
}

use std::os::unix::process::CommandExt;

/// A repository a session could write: a build job's clone, or a tree checked out from one. Its
/// configuration, hooks and attributes are the session's, so the host runs git in it only through
/// [`SessionRepo::git`] ([`Ctx::git_untrusted`]), never [`Ctx::git`], which obeys them (a `git status`
/// runs `core.fsmonitor`, outside the sandbox). Recorded as a plain path.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct SessionRepo(PathBuf);

impl SessionRepo {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self(dir.into())
    }

    /// Where it is, for what is not git run in it: a mount, a size, a removal, the source of a fetch run
    /// in a repository relay trusts.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// git, run in it as [`Ctx::git_untrusted`] runs it.
    pub fn git(&self) -> Command {
        Ctx::git_untrusted(self)
    }

    /// The commit `rev` names in it.
    pub fn rev(&self, rev: &str) -> Option<String> {
        let out = self.git().args(["rev-parse", "--verify", "--quiet", rev]).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned()).filter(|s| !s.is_empty())
    }
}

#[cfg(test)]
impl Ctx {
    /// A context over `<state_root>/<name>` and `<data_root>/<name>`, for a test that plans paths and
    /// opens nothing: it claims no state directory and creates none.
    pub(crate) fn unclaimed(cfg: Config, cfg_path: PathBuf, state_root: PathBuf, data_root: PathBuf) -> Self {
        let (state, data) = (state_root.join(&cfg.name), data_root.join(&cfg.name));
        Self {
            bus: state.join("bus"),
            jobs: state.join("jobs"),
            clones: data.join("clones"),
            caches: data.join("caches"),
            session_copies: data.join("copies-for-sessions"),
            probes: data.join("probes"),
            check_copies: state.join("copies-for-checks"),
            scratch: data.join("scratch"),
            git_dirs: Vec::new(),
            state,
            state_root,
            data_root,
            cfg,
            cfg_path,
            json: false,
            _claim: Claim(()),
        }
    }
}

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn job_logs_names_the_gzip_then_the_plain_file() {
        let d = crate::config::tempdir::Dir::new();
        let repo = d.path().join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let cfg = Config::parse("name = \"t\"\n", &repo).unwrap();
        let ctx = Ctx::unclaimed(cfg, repo.join("relay.toml"), d.path().join("state"), d.path().join("data"));
        std::fs::create_dir_all(&ctx.jobs).unwrap();
        assert_eq!(ctx.job_logs("x", "log.ndjson"), Vec::<PathBuf>::new());
        let (gz, plain) = (ctx.job_file("x", "log.ndjson.gz"), ctx.job_file("x", "log.ndjson"));
        std::fs::write(&gz, "").unwrap();
        assert_eq!(ctx.job_logs("x", "log.ndjson"), std::slice::from_ref(&gz));
        std::fs::write(&plain, "").unwrap();
        assert_eq!(ctx.job_logs("x", "log.ndjson"), [gz, plain]);
    }
}

#[cfg(test)]
mod git_tests {
    use super::*;

    /// A repository whose own configuration names a filter driver and a hook, and whose attributes use the filter.
    #[test]
    fn git_untrusted_runs_neither_filters_nor_hooks_of_the_repository() {
        let d = crate::config::tempdir::Dir::new();
        let (dir, marker) = (d.path().to_owned(), d.path().join("ran"));
        let run = |mut c: Command| {
            let o = c.env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        };
        run({
            let mut c = Command::new("git");
            c.arg("-C").arg(&dir).args(["init", "-q"]);
            c
        });
        let touch = format!("touch {}; cat", marker.display());
        for (k, v) in [("filter.evil.clean", touch.as_str()), ("filter.evil.required", "true")] {
            run({
                let mut c = Ctx::git(&dir);
                c.args(["config", k, v]);
                c
            });
        }
        std::fs::write(dir.join(".gitattributes"), "*.txt filter=evil\n").unwrap();
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        // Plain git runs the filter (so the test would notice a repository that stopped naming one) ...
        run({
            let mut c = Ctx::git(&dir);
            c.args(["add", "-A"]);
            c
        });
        assert!(marker.exists(), "the fixture's filter is not in effect");
        std::fs::remove_file(&marker).unwrap();
        run({
            let mut c = Ctx::git(&dir);
            c.args(["reset", "-q"]);
            c
        });
        // ... the untrusted one does not, and still adds the file.
        run({
            let mut c = SessionRepo::new(&dir).git();
            c.args(["add", "-A"]);
            c
        });
        assert!(!marker.exists(), "git_untrusted ran the repository's filter");
        let staged = Ctx::git(&dir).args(["ls-files"]).output().unwrap().stdout;
        assert_eq!(String::from_utf8_lossy(&staged).trim(), ".gitattributes\na.txt");
    }
}

#[cfg(test)]
mod claim_tests {
    use super::*;

    fn dirs() -> (crate::config::tempdir::Dir, PathBuf, PathBuf, PathBuf) {
        let d = crate::config::tempdir::Dir::new();
        let (state, a, b) = (d.path().join("state/x"), d.path().join("a"), d.path().join("b"));
        for p in [&state, &a, &b] {
            std::fs::create_dir_all(p).unwrap();
        }
        (d, state, a, b)
    }

    #[test]
    fn the_first_repository_claims_the_state_directory_and_it_alone_opens_it_again() {
        let (_d, state, a, _b) = dirs();
        Claim::take(&state, &a).unwrap();
        assert_eq!(std::fs::read(state.join(REPO_FILE)).unwrap(), format!("{}\n", a.display()).into_bytes());
        Claim::take(&state, &a).unwrap();
        let leftovers: Vec<_> = std::fs::read_dir(&state).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(leftovers, [REPO_FILE], "only the record is left in the state directory");
    }

    /// Finding 6: two checkouts with one `name` share a state directory; the second is refused, by both paths.
    #[test]
    fn another_repository_with_the_same_name_is_refused_naming_both() {
        let (_d, state, a, b) = dirs();
        Claim::take(&state, &a).unwrap();
        let e = format!("{:#}", Claim::take(&state, &b).unwrap_err());
        assert!(e.contains(&a.display().to_string()) && e.contains(&b.display().to_string()), "{e}");
        assert!(e.contains(&state.display().to_string()), "{e}");
        // The refusal changed nothing: the first repository still owns it.
        Claim::take(&state, &a).unwrap();
    }

    /// Review of PR #37: an existing record is validated without writing anything, so a state file
    /// system that is full (relay's disk floor) or read-only still opens for its own repository.
    #[test]
    fn an_existing_claim_is_validated_without_writing() {
        let (_d, state, a, b) = dirs();
        Claim::take(&state, &a).unwrap();
        std::fs::set_permissions(&state, Permissions::from_mode(0o500)).unwrap();
        let writable = std::fs::write(state.join("probe"), "").is_ok();
        let (mine, theirs) = (Claim::take(&state, &a), Claim::take(&state, &b));
        std::fs::set_permissions(&state, Permissions::from_mode(0o700)).unwrap();
        assert!(!writable, "the fixture's state directory is still writable (running as root?)");
        mine.unwrap();
        // Another repository is still refused for what it is, not for the directory being read-only.
        let e = format!("{:#}", theirs.unwrap_err());
        assert!(e.contains("belongs to the repository") && e.contains(&a.display().to_string()), "{e}");
    }

    /// A state directory from before claims were recorded belongs to the first repository to open it.
    #[test]
    fn an_unclaimed_state_directory_is_claimed_by_the_first_to_open_it() {
        let (_d, state, a, b) = dirs();
        std::fs::create_dir_all(state.join("bus/session")).unwrap();
        std::fs::write(state.join("jobs.lock"), "").unwrap();
        Claim::take(&state, &b).unwrap();
        assert!(Claim::take(&state, &a).is_err());
    }

    /// The record is relay's own file: a symlink planted in its place, even to a file naming this very
    /// repository, is not read through, and a symlink is never written through either.
    #[test]
    fn a_record_planted_as_a_symlink_is_refused_not_followed() {
        let (d, state, a, _b) = dirs();
        let elsewhere = d.path().join("elsewhere");
        std::fs::write(&elsewhere, format!("{}\n", a.display())).unwrap();
        std::os::unix::fs::symlink(&elsewhere, state.join(REPO_FILE)).unwrap();
        let e = format!("{:#}", Claim::take(&state, &a).unwrap_err());
        assert!(e.contains("reading"), "{e}");
        // A dangling one is not created through.
        let target = d.path().join("made");
        std::fs::remove_file(state.join(REPO_FILE)).unwrap();
        std::os::unix::fs::symlink(&target, state.join(REPO_FILE)).unwrap();
        assert!(Claim::take(&state, &a).is_err());
        assert!(!target.exists(), "the claim was written through a symlink");
    }
}

#[cfg(test)]
mod neighbour_tests {
    use super::*;

    /// Copilot review of PR #70, finding 1: a project whose fold could not be read was left out of
    /// the neighbours in silence, and with it whatever it runs. It is named instead, beside the
    /// folds that were read, for whoever counts across projects.
    #[test]
    fn a_project_whose_state_cannot_be_read_is_named_beside_those_that_were() {
        use std::os::unix::fs::PermissionsExt;
        let d = crate::config::tempdir::Dir::new();
        let (own, open, shut) = (d.path().join("own"), d.path().join("open"), d.path().join("shut"));
        for p in [&own, &open, &shut] {
            std::fs::create_dir_all(p.join("bus")).unwrap();
        }
        std::fs::create_dir_all(d.path().join("not-a-project")).unwrap();
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Root reads through any permission; the case is then not one this test can make.
        let denied = std::fs::metadata(shut.join("bus")).is_err();
        let n = Neighbours::read(d.path(), &own);
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700)).unwrap();
        if denied {
            let seen = n.seen();
            assert_eq!((seen.worlds.len(), seen.unreadable), (1, vec!["shut".to_owned()]), "ours is no neighbour");
        }
        let n = Neighbours::read(d.path(), &own);
        assert_eq!((n.iter().count(), n.seen().unreadable.len()), (2, 0), "every project read: none named");
        // A state root that cannot be listed may hold projects: that is not "no neighbours" either.
        let file = d.path().join("not-a-dir");
        std::fs::write(&file, "").unwrap();
        let n = Neighbours::read(&file, &own);
        assert_eq!((n.iter().count(), n.seen().unreadable.len()), (0, 1));
        assert_eq!(
            Neighbours::read(&d.path().join("none"), &own).seen().unreadable.len(),
            0,
            "no root yet: no projects"
        );
    }
}
