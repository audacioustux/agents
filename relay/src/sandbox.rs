//! What a session can see, as a declarative mount plan, and its bubblewrap
//! command line. The same for every harness.
//!
//! The machine is read-only underneath. On top, in layers (a later layer
//! wins; within a layer, parents come before children):
//!
//! | layer | what | mount |
//! | --- | --- | --- |
//! | 1 | `sandbox.hide` (default: the repository's siblings); the user's runtime dir and host sockets | hidden |
//! | 2 | the repository, and its git directories when it is a linked worktree | read-only |
//! | 3 | every home of every harness but the session's own; its own home; what in it the host runs or obeys (settings, hooks, scripts) | hidden; writable; read-only |
//! | 4 | `sandbox.caches`: relay's own directory for each, never the host's | writable |
//! | 5 | `sandbox.hide_home` (credential stores) | hidden |
//! | 6 | relay's own state and clones | hidden |
//! | 7 | the job's own clone and directory; its inbox (what relay writes for it), and in a clone each of `session.skills` it lacks, from the repository | writable; read-only |
//!
//! Layer 3 is one layer, ordered by depth, so a protected directory that holds other homes (omp's
//! `profiles`) is mounted before they are hidden inside it.
//!
//! A path that does not exist cannot be mounted, and is left out, unless a writable mount above it
//! would let the session create it: then a path the plan keeps from the session (protected config
//! that is not there yet, such as a `settings.json` or a `hooks/` the account never had) gets a
//! [`Mount::Placeholder`], made empty on the host and mounted read-only, so the session cannot be the
//! one to create it.
//!
//! `/tmp` is not a layer: it is the job's scratch directory on disk (`Ctx::job_tmp`), bound there,
//! never a RAM tmpfs. A hidden directory is an empty tmpfs made read-only once everything inside it
//! has been mounted, so a write to it fails instead of filling RAM.
//!
//! A read-only mount does not stop a process connecting to a Unix socket in
//! it, so sockets are hidden, not just read-only. The network stays shared,
//! since the session needs its provider's API, and with it abstract sockets.

use std::ffi::OsString;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};

use regex::Regex;

use crate::ctx::Ctx;

#[derive(Debug)]
pub struct Mounts<'a> {
    pub home: &'a crate::harness::Home,
    pub workdir: Option<&'a Path>,
    /// The session's own directory (its session store), writable: relay writes nothing in it.
    pub scratch: &'a Path,
    /// What relay wrote for the session (its prompt file), read-only: a session that could write
    /// there could plant a symlink for relay's next write to follow.
    pub inbox: Option<&'a Path>,
    /// A directory on disk, bound at `/tmp` (and named by `TMPDIR`); never RAM.
    pub tmp: &'a Path,
    pub cwd: &'a Path,
    /// Whether the session's own account is mounted. A check run on its work is not the session: it
    /// gets no sign-in to read and nothing of the account to write.
    pub account: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mount {
    Hidden,
    ReadOnly,
    Writable,
    /// Writable, with this directory's contents instead of the host's.
    From(PathBuf),
    /// Read-only, with this directory's contents: a skill directory of the repository, shown in a clone
    /// that lacks it. The session reads nothing new there: the repository is mounted already.
    ReadOnlyFrom(PathBuf),
    /// A hidden or read-only path that is not there, under a writable mount: made empty first (a
    /// directory, or a file; see [`seed`]), then mounted read-only, so the session cannot create it.
    Placeholder {
        dir: bool,
    },
}

/// The mounts, in the order bubblewrap must apply them.
pub fn plan(ctx: &Ctx, user_home: &Path, m: &Mounts<'_>) -> Vec<(PathBuf, Mount)> {
    let cfg = &ctx.cfg;
    let own = crate::accounts::harness_of(m.home);
    let own_writable = if m.account { own.writable(m.home, user_home) } else { Vec::new() };
    // Its own home, and its sign-in where that lives outside the home (puku-cli's), are not another's.
    let other_homes = crate::harness::ALL
        .iter()
        .flat_map(|h| h.home_paths(user_home))
        .filter(|p| !m.account || (*p != m.home.dir && !own_writable.contains(p)));
    let own_protected = if m.account { own.protected_kinds(m.home) } else { Vec::new() };
    // What the adapter says each protected path is; anything else kept from the session that is not
    // there (a hidden store under the account) is a directory.
    let kinds: std::collections::BTreeMap<PathBuf, crate::harness::Kind> = own_protected.iter().cloned().collect();
    let all = |paths: Vec<PathBuf>, mount: Mount| paths.into_iter().map(|p| (p, mount.clone())).collect::<Vec<_>>();
    let skills = m.workdir.into_iter().flat_map(move |clone| {
        cfg.session.skills.iter().map(move |r| (clone.join(r), Mount::ReadOnlyFrom(cfg.repo.join(r))))
    });
    let layers: [Vec<(PathBuf, Mount)>; 7] = [
        all(cfg.hidden_dirs().into_iter().chain([runtime_dir()]).chain(host_sockets()).collect(), Mount::Hidden),
        all([cfg.repo.clone()].into_iter().chain(ctx.git_dirs.iter().cloned()).collect(), Mount::ReadOnly),
        all(other_homes.collect(), Mount::Hidden)
            .into_iter()
            .chain(all(own_writable, Mount::Writable))
            .chain(all(own_protected.into_iter().map(|(p, _)| p).collect(), Mount::ReadOnly))
            .collect(),
        cfg.sandbox.caches.iter().map(|r| (user_home.join(r), Mount::From(ctx.caches.join(r)))).collect(),
        all(cfg.sandbox.hide_home.iter().map(|r| user_home.join(r)).collect(), Mount::Hidden),
        all(vec![ctx.state_root.clone(), ctx.data_root.clone()], Mount::Hidden),
        all(m.workdir.into_iter().chain([m.scratch]).map(Path::to_path_buf).collect(), Mount::Writable)
            .into_iter()
            .chain(all(m.inbox.map(Path::to_path_buf).into_iter().collect(), Mount::ReadOnly))
            .chain(skills)
            .collect(),
    ];
    let mut out: Vec<(PathBuf, Mount)> = Vec::new();
    for (p, mount) in layers.into_iter().flat_map(|mut layer| {
        layer.sort_by_key(|(p, _)| p.components().count());
        layer
    }) {
        if let Mount::ReadOnlyFrom(src) = &mount {
            // Only a directory of the repository itself, and only where the clone has nothing of its own
            // (a copy tracked on its branch wins).
            if src.canonicalize().is_ok_and(|s| s.starts_with(&cfg.repo) && s.is_dir()) && lacks(&p) {
                out.push((p, mount));
            }
            continue;
        }
        if p.exists() {
            out.push((p, mount));
            continue;
        }
        let kept_from_session = matches!(mount, Mount::Hidden | Mount::ReadOnly);
        // Under relay's own cache directory (`From`), what the session creates is not the host's.
        let creatable = out.iter().any(|(w, k)| *k == Mount::Writable && p.starts_with(w));
        if kept_from_session && creatable {
            let dir = kinds.get(&p).is_none_or(|k| *k == crate::harness::Kind::Dir);
            out.push((p.clone(), Mount::Placeholder { dir }));
        }
    }
    out
}

/// Makes the placeholder `p` exist on the host, empty: a directory, or a file (`{}` for JSON, so the
/// owner's harness finds valid, empty settings there later). Only through its parent opened without
/// following a symlink, and only where nothing is (`mkdir`, `O_EXCL | O_NOFOLLOW`).
fn seed(p: &Path, dir: bool) -> std::io::Result<()> {
    use rustix::fs::{Mode, OFlags};
    let (Some(parent), Some(name)) = (p.parent(), p.file_name()) else {
        return Err(std::io::ErrorKind::InvalidInput.into());
    };
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let at = rustix::fs::open(parent, flags, Mode::empty())?;
    if dir {
        rustix::fs::mkdirat(&at, name, Mode::from_raw_mode(0o755))?;
    } else {
        let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let file = rustix::fs::openat(&at, name, flags, Mode::from_raw_mode(0o644))?;
        if p.extension().is_some_and(|x| x == "json") {
            std::io::Write::write_all(&mut std::fs::File::from(file), b"{}\n")?;
        }
    }
    Ok(())
}

/// Whether a clone lacks `p`: nothing is there, or only the empty directory an earlier mount left.
fn lacks(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        Ok(meta) => meta.is_dir() && std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_none()),
    }
}

/// Makes the directory `p` under the clone `root` exist, to mount on: each missing directory is made by
/// [`seed`], and one that is there must be a real directory, so nothing a session left in its clone (a
/// symlink) is followed.
fn mount_point(root: &Path, p: &Path) -> std::io::Result<()> {
    let rel = p.strip_prefix(root).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    let mut at = root.to_path_buf();
    for c in rel.components() {
        at.push(c);
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(std::io::ErrorKind::NotADirectory.into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => seed(&at, true)?,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// `$XDG_RUNTIME_DIR` (`/run/user/<uid>`): the user's D-Bus, systemd and agent sockets.
fn runtime_dir() -> PathBuf {
    PathBuf::from(format!("/run/user/{}", rustix::process::getuid().as_raw()))
}

/// Unix sockets under `/run` (outside the runtime dir, which is hidden whole),
/// such as a container engine's, a few levels deep.
fn host_sockets() -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_socket() {
                out.push(e.path());
            } else if t.is_dir() && depth > 0 && e.path() != runtime_dir() {
                walk(&e.path(), depth - 1, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(Path::new("/run"), 4, &mut out);
    out
}

pub fn args(ctx: &Ctx, user_home: &Path, m: &Mounts<'_>, env: Vec<(OsString, OsString)>) -> Vec<OsString> {
    let mut a: Vec<OsString> =
        ["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--bind"].map(OsString::from).to_vec();
    a.extend([m.tmp.as_os_str().to_owned(), "/tmp".into()]);
    // A hidden directory is an empty tmpfs, made read-only once every mount has been made inside it:
    // a write fails loudly instead of filling RAM.
    // `/dev/shm` is a RAM tmpfs too, capped at `sandbox.shm_mb` (a write past it fails), or at 0 sealed
    // like a hidden directory.
    let shm_mb = ctx.cfg.sandbox.shm_mb;
    let mut sealed = Vec::new();
    if shm_mb == 0 {
        sealed.push(PathBuf::from("/dev/shm"));
    } else {
        a.extend(["--size".into(), (shm_mb << 20).to_string().into()]);
    }
    a.extend(["--tmpfs", "/dev/shm"].map(OsString::from));
    for (p, mount) in plan(ctx, user_home, m) {
        let (flag, src) = match &mount {
            Mount::Hidden if p.is_dir() => {
                sealed.push(p.clone());
                ("--tmpfs", None)
            }
            Mount::Hidden => ("--ro-bind", Some(Path::new("/dev/null"))),
            Mount::ReadOnly => ("--ro-bind", Some(p.as_path())),
            Mount::Writable => ("--bind", Some(p.as_path())),
            Mount::From(src) => {
                let _ = std::fs::create_dir_all(src);
                ("--bind", Some(src.as_path()))
            }
            // Never left to bubblewrap, which would make the mount point through a symlink in the clone.
            Mount::ReadOnlyFrom(src) => match m.workdir.map(|clone| mount_point(clone, &p)) {
                Some(Ok(())) => ("--ro-bind", Some(src.as_path())),
                _ => continue,
            },
            // Made empty on the host, then mounted read-only like any protected path. Should that fail
            // (its parent is missing, or not a real directory), bubblewrap's own empty, read-only stand-in.
            Mount::Placeholder { dir } => match seed(&p, *dir) {
                Ok(()) => ("--ro-bind", Some(p.as_path())),
                Err(_) if p.exists() => ("--ro-bind", Some(p.as_path())),
                Err(_) if *dir => {
                    sealed.push(p.clone());
                    ("--tmpfs", None)
                }
                Err(_) => ("--ro-bind", Some(Path::new("/dev/null"))),
            },
        };
        a.push(flag.into());
        a.extend(src.map(OsString::from));
        a.push(p.into());
    }
    for p in sealed {
        a.extend(["--remount-ro".into(), p.into()]);
    }
    a.extend(
        ["--unshare-pid", "--unshare-ipc", "--unshare-uts", "--die-with-parent", "--new-session", "--clearenv"]
            .map(OsString::from),
    );
    for (k, v) in env.into_iter().chain([("TMPDIR".into(), "/tmp".into())]) {
        a.extend(["--setenv".into(), k, v]);
    }
    a.extend(["--chdir".into(), m.cwd.into()]);
    a
}

/// The variables that say where a process on the host stands (its working and temporary
/// directories), which a session never takes from any layer of its environment: it stands in its own
/// clone, with its own `/tmp`. A development environment's record leaves them out too
/// (`systems::devshell`), reading this same list.
pub const WHERE_IT_STANDS: [&str; 5] = ["TMPDIR", "TEMP", "TMP", "PWD", "OLDPWD"];

/// The environment a session gets: [`Ctx::job_env`] (built from the config, never
/// the caller's) minus names matching `sandbox.env_deny`, then the invocation's own variables
/// (which may name what the filter removes, such as `CLAUDE_CONFIG_DIR`).
pub fn session_env(ctx: &Ctx, inv: &crate::harness::Invocation) -> Vec<(OsString, OsString)> {
    let deny = Regex::new(&ctx.cfg.sandbox.env_deny).expect("validated at load");
    let mut env: Vec<(OsString, OsString)> = ctx
        .job_env()
        .without(&deny)
        .vars()
        .filter(|(k, _)| !WHERE_IT_STANDS.contains(&k.to_string_lossy().as_ref()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    // Signing keys are hidden, so git inside cannot sign: say so up front
    // rather than let every session find out by a failed commit.
    let git = [
        ("GIT_CONFIG_COUNT", "2"),
        ("GIT_CONFIG_KEY_0", "commit.gpgsign"),
        ("GIT_CONFIG_VALUE_0", "false"),
        ("GIT_CONFIG_KEY_1", "tag.gpgsign"),
        ("GIT_CONFIG_VALUE_1", "false"),
    ]
    .map(|(k, v)| (OsString::from(k), OsString::from(v)));
    env.retain(|(name, _)| !name.to_string_lossy().starts_with("GIT_CONFIG_"));
    env.extend(git);
    for (k, v) in &inv.env {
        env.retain(|(name, _)| name != k);
        env.extend(v.clone().map(|v| (k.clone(), v)));
    }
    // Last, so no layer above (`session.env`, a development shell) can put another interpreter first.
    if !inv.path_first.is_empty() {
        let rest = env.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.clone()).unwrap_or_default();
        let dirs = inv.path_first.iter().cloned().chain(std::env::split_paths(&rest));
        env.retain(|(name, _)| name != "PATH");
        env.push(("PATH".into(), crate::host::path_of(dirs)));
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, tempdir::Dir};
    use crate::harness::Home;

    fn ctx(root: &Path) -> Ctx {
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let cfg = Config::parse("name = \"t\"\n[sandbox]\nhide = []\ncaches = []\nhide_home = []\n", &repo).unwrap();
        Ctx::unclaimed(cfg, repo.join("relay.toml"), root.join("state"), root.join("data"))
    }

    fn plan_for(root: &Path, home: &Home) -> Vec<(PathBuf, Mount)> {
        let ctx = ctx(root);
        let (scratch, tmp) = (root.join("state/t/jobs/j.d"), root.join("data/t/scratch/j"));
        let m = Mounts {
            home,
            workdir: None,
            scratch: &scratch,
            inbox: None,
            tmp: &tmp,
            cwd: &ctx.cfg.repo,
            account: true,
        };
        plan(&ctx, &root.join("user"), &m)
    }

    fn mount_of<'p>(plan: &'p [(PathBuf, Mount)], p: &Path) -> Option<&'p Mount> {
        plan.iter().find(|(q, _)| q == p).map(|(_, m)| m)
    }

    /// Audit finding 4: protected config the account does not have yet was left out of the plan, so the
    /// session could create it (a `settings.json` with a hook the owner's next claude runs).
    #[test]
    fn protected_config_that_is_not_there_gets_a_placeholder() {
        let d = Dir::new();
        let dir = d.path().join("user/.claude");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "mine").unwrap();
        let home = Home { harness: "claude", label: "default".into(), dir: dir.clone() };
        let plan = plan_for(d.path(), &home);
        assert_eq!(mount_of(&plan, &dir.join("settings.json")), Some(&Mount::Placeholder { dir: false }), "{plan:?}");
        assert_eq!(mount_of(&plan, &dir.join("hooks")), Some(&Mount::Placeholder { dir: true }));
        assert_eq!(
            mount_of(&plan, &dir.join("CLAUDE.md")),
            Some(&Mount::ReadOnly),
            "what is there is mounted as before"
        );
        let at = |p: &Path| plan.iter().position(|(q, _)| q == p).unwrap();
        assert!(at(&dir) < at(&dir.join("hooks")), "the writable home comes first, its placeholders on top");
        // Nothing is created by planning; a path under no writable mount gets no placeholder at all.
        assert!(!dir.join("settings.json").exists());
        assert!(mount_of(&plan, &d.path().join("user/.ssh")).is_none());
    }

    /// A placeholder is what the adapter says the path is, whatever its name: puku's `PUKU.md` is a
    /// file and its `rules` and `workflows` directories. Its sign-in lives outside the home and is
    /// its own session's to renew, while another home's is hidden.
    #[test]
    fn puku_placeholders_take_their_kind_from_the_adapter_and_its_sign_in_is_its_own() {
        let d = Dir::new();
        let user = d.path().join("user");
        let dir = user.join(".puku-cli");
        for p in [dir.clone(), user.join(".config/pukucode"), user.join(".config/pukucode.work")] {
            std::fs::create_dir_all(p).unwrap();
        }
        let home = Home { harness: "puku", label: "default".into(), dir: dir.clone() };
        let plan = plan_for(d.path(), &home);
        assert_eq!(mount_of(&plan, &dir.join("PUKU.md")), Some(&Mount::Placeholder { dir: false }), "{plan:?}");
        assert_eq!(mount_of(&plan, &dir.join("settings.json")), Some(&Mount::Placeholder { dir: false }));
        assert_eq!(mount_of(&plan, &dir.join("rules")), Some(&Mount::Placeholder { dir: true }));
        assert_eq!(mount_of(&plan, &dir.join("workflows")), Some(&Mount::Placeholder { dir: true }));
        assert_eq!(mount_of(&plan, &user.join(".config/pukucode")), Some(&Mount::Writable));
        assert_eq!(mount_of(&plan, &user.join(".config/pukucode.work")), Some(&Mount::Hidden));
    }

    /// Re-review of #40: a harness's helpers come first on a run's `PATH` whatever `session.env` names,
    /// and the account's own variables (puku's `HOME`) win over the job's.
    #[test]
    fn helpers_lead_the_path_and_the_accounts_variables_win() {
        let d = Dir::new();
        let repo = d.path().join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let conf = "name = \"t\"\n[session.env]\nPATH = \"/usr/local/bin:/opt/node/bin\"\nHOME = \"/job\"\n";
        let cfg = Config::parse(conf, &repo).unwrap();
        let ctx = Ctx::unclaimed(cfg, repo.join("relay.toml"), d.path().join("state"), d.path().join("data"));
        let mut inv = crate::harness::Invocation::new("puku-cli");
        inv.env.push(("HOME".into(), Some("/home/u".into())));
        inv.path_first.push(PathBuf::from("/opt/node/bin"));
        let env = session_env(&ctx, &inv);
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.to_string_lossy().into_owned());
        assert_eq!(get("PATH").as_deref(), Some("/opt/node/bin:/usr/local/bin"));
        assert_eq!(get("HOME").as_deref(), Some("/home/u"));
    }

    /// The default omp profile is `~/.omp`, which holds the others: its session may not make a new
    /// profile (relay would discover it as an account), and the protected `profiles` must not show the
    /// other profiles again, which are hidden inside it.
    #[test]
    fn omp_profiles_are_protected_and_still_hidden() {
        let d = Dir::new();
        let root = d.path().join("user/.omp");
        std::fs::create_dir_all(root.join("agent")).unwrap();
        let home = Home { harness: "omp", label: "default".into(), dir: root.clone() };
        let plan = plan_for(d.path(), &home);
        assert_eq!(mount_of(&plan, &root.join("profiles")), Some(&Mount::Placeholder { dir: true }), "{plan:?}");
        std::fs::create_dir_all(root.join("profiles/work")).unwrap();
        let plan = plan_for(d.path(), &home);
        let at = |p: &Path| plan.iter().position(|(q, _)| q == p).unwrap();
        assert_eq!(mount_of(&plan, &root.join("profiles")), Some(&Mount::ReadOnly));
        assert_eq!(mount_of(&plan, &root.join("profiles/work")), Some(&Mount::Hidden));
        assert!(at(&root.join("profiles")) < at(&root.join("profiles/work")), "hidden after, so it stays hidden");
    }

    /// A context whose project lists two skill directories, and the mounts of a build job's run in `clone`.
    fn skills_ctx(root: &Path) -> Ctx {
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let conf = "name = \"t\"\n[session]\nskills = [\".claude/skills\", \".omp/skills\"]\n\
                    [sandbox]\nhide = []\ncaches = []\nhide_home = []\n";
        let cfg = Config::parse(conf, &repo).unwrap();
        Ctx::unclaimed(cfg, repo.join("relay.toml"), root.join("state"), root.join("data"))
    }

    fn in_clone<'a>(home: &'a Home, clone: &'a Path, tmp: &'a Path) -> Mounts<'a> {
        Mounts { home, workdir: Some(clone), scratch: tmp, inbox: None, tmp, cwd: clone, account: false }
    }

    /// A build job's clone is made from git, so it lacks the skills a project keeps out of it: each
    /// `session.skills` directory the repository has is shown there, read-only, from the repository.
    #[test]
    fn a_skill_directory_a_clone_lacks_is_the_repositorys_read_only() {
        let d = Dir::new();
        let ctx = skills_ctx(d.path());
        let repo = ctx.cfg.repo.clone();
        std::fs::create_dir_all(repo.join(".claude/skills/review")).unwrap();
        std::fs::write(repo.join(".claude/skills/review/SKILL.md"), "x").unwrap();
        // A symlink out of the repository is not the repository's to show.
        std::fs::create_dir_all(repo.join(".omp")).unwrap();
        std::fs::create_dir_all(d.path().join("outside")).unwrap();
        std::os::unix::fs::symlink(d.path().join("outside"), repo.join(".omp/skills")).unwrap();
        let (user, clone, tmp) = (d.path().join("user"), d.path().join("clone"), d.path().join("tmp"));
        std::fs::create_dir_all(clone.join(".claude")).unwrap();
        std::fs::create_dir_all(&tmp).unwrap();
        let home = Home { harness: "claude", label: "default".into(), dir: user.join(".claude") };
        let m = in_clone(&home, &clone, &tmp);
        let shown = clone.join(".claude/skills");
        let plan_now = || plan(&ctx, &user, &m);
        let p = plan_now();
        assert_eq!(mount_of(&p, &shown), Some(&Mount::ReadOnlyFrom(repo.join(".claude/skills"))), "{p:?}");
        assert!(mount_of(&p, &clone.join(".omp/skills")).is_none(), "{p:?}");
        let at = |q: &Path| p.iter().position(|(x, _)| x == q).unwrap();
        assert!(at(&clone) < at(&shown), "on top of the clone");
        assert!(!shown.exists(), "nothing is created by planning");

        let a = args(&ctx, &user, &m, Vec::new());
        let bind = [OsString::from("--ro-bind"), repo.join(".claude/skills").into(), shown.clone().into()];
        assert!(a.windows(3).any(|w| w == bind), "{a:?}");
        assert!(shown.is_dir() && std::fs::read_dir(&shown).unwrap().next().is_none(), "an empty mount point");
        assert_eq!(mount_of(&plan_now(), &shown), Some(&Mount::ReadOnlyFrom(repo.join(".claude/skills"))));

        // The clone's own copy, tracked on its branch, is the job's: it is not covered.
        std::fs::write(shown.join("own.md"), "x").unwrap();
        assert!(mount_of(&plan_now(), &shown).is_none());
        // A read-only job stands in the repository, which has them already.
        let none = Mounts { workdir: None, cwd: &repo, ..in_clone(&home, &clone, &tmp) };
        assert!(!plan(&ctx, &user, &none).iter().any(|(_, k)| matches!(k, Mount::ReadOnlyFrom(_))));
    }

    /// A session that left a symlink in its clone where a skill directory goes does not have the host
    /// make a directory wherever it points: that directory is left out of the run instead.
    #[test]
    fn a_skill_directorys_mount_point_is_never_made_through_a_symlink() {
        let d = Dir::new();
        let ctx = skills_ctx(d.path());
        let repo = ctx.cfg.repo.clone();
        std::fs::create_dir_all(repo.join(".claude/skills/review")).unwrap();
        let (user, clone, tmp) = (d.path().join("user"), d.path().join("clone"), d.path().join("tmp"));
        let elsewhere = d.path().join("elsewhere");
        for p in [&clone, &tmp, &elsewhere] {
            std::fs::create_dir_all(p).unwrap();
        }
        std::os::unix::fs::symlink(&elsewhere, clone.join(".claude")).unwrap();
        let home = Home { harness: "claude", label: "default".into(), dir: user.join(".claude") };
        let a = args(&ctx, &user, &in_clone(&home, &clone, &tmp), Vec::new());
        let source = repo.join(".claude/skills");
        assert!(!a.iter().any(|x| x.as_os_str() == source.as_os_str()), "{a:?}");
        assert!(!elsewhere.join("skills").exists(), "a directory was made through the symlink");
    }

    #[test]
    fn a_placeholder_is_seeded_empty_and_never_through_a_symlink() {
        let d = Dir::new();
        let home = d.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        seed(&home.join("settings.json"), false).unwrap();
        assert_eq!(std::fs::read_to_string(home.join("settings.json")).unwrap(), "{}\n");
        seed(&home.join("CLAUDE.md"), false).unwrap();
        assert_eq!(std::fs::read_to_string(home.join("CLAUDE.md")).unwrap(), "");
        seed(&home.join("hooks"), true).unwrap();
        assert!(home.join("hooks").is_dir());
        // Something already there (a planted symlink included) is left alone, and nothing is followed.
        let elsewhere = d.path().join("elsewhere");
        std::os::unix::fs::symlink(&elsewhere, home.join("settings.local.json")).unwrap();
        assert!(seed(&home.join("settings.local.json"), false).is_err());
        assert!(!elsewhere.exists());
        std::fs::create_dir(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, home.join("agent")).unwrap();
        assert!(seed(&home.join("agent/config.yml"), false).is_err(), "a symlinked parent is not followed");
        assert!(!elsewhere.join("config.yml").exists());
    }
}
