//! session: the commits a job is pinned to, checked where git says them, never taken from the command
//! relay ran. A clone starts at exactly the commit it was made for (a build job's `--base`, the commit
//! a review judges) or its session does not start; a build job's tip is collected (fetched, reviewed,
//! ended done) only while it still has its `--base` as an ancestor.

use std::process::Command;

/// A commit as a refusal names it: its first twelve characters.
fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

/// Refuses a clone whose `HEAD` (`head`, as `git rev-parse HEAD` gave it there) is not `want`, the
/// commit `what` names (`the base it was queued with (--base)`). The session is not started on it.
pub(super) fn head_is(head: Option<&str>, want: &str, what: &str) -> Result<(), String> {
    match head {
        Some(h) if h == want => Ok(()),
        Some(h) => {
            Err(format!("the clone's HEAD is {}, not {what}, {}: the session was not started", short(h), short(want)))
        }
        None => {
            Err(format!("the clone has no HEAD, so it is not at {what}, {}: the session was not started", short(want)))
        }
    }
}

/// Why `job`'s `tip` is not collected: it does not have `base`, the commit the job was queued to start
/// from, as an ancestor (`git merge-base --is-ancestor`, run by `git`, in a repository that has both).
/// `None` when it does. Anything else git says (a commit it does not have) refuses too.
pub fn lost_base(git: &mut Command, job: &str, base: &str, tip: &str) -> Option<String> {
    let held = git.args(["merge-base", "--is-ancestor", base, tip]).output().is_ok_and(|o| o.status.success());
    (!held)
        .then(|| format!("{job}'s tip {} does not have its base {} as an ancestor (--base)", short(tip), short(base)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::Ctx;

    #[test]
    fn a_clone_is_refused_unless_its_head_is_the_commit_asked_for() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        assert_eq!(head_is(Some(&a), &a, "the base"), Ok(()));
        let why = head_is(Some(&b), &a, "the base it was queued with (--base)").unwrap_err();
        assert!(why.contains(&"b".repeat(12)) && why.contains(&"a".repeat(12)) && why.contains("--base"), "{why}");
        assert!(why.contains("not started") && !why.contains(&a), "shortened: {why}");
        let why = head_is(None, &a, "the commit it is to judge").unwrap_err();
        assert!(why.contains("no HEAD") && why.contains("not started"), "{why}");
    }

    #[test]
    fn a_tip_is_collected_only_while_it_has_its_base_as_an_ancestor() {
        let d = crate::config::tempdir::Dir::new();
        let repo = d.path().to_owned();
        let git = |args: &[&str]| {
            let out = Ctx::git(&repo)
                .args(["-c", "user.name=t", "-c", "user.email=t@test.invalid", "-c", "commit.gpgsign=false"])
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "one"]);
        let one = git(&["rev-parse", "HEAD"]);
        git(&["commit", "-q", "--allow-empty", "-m", "two"]);
        let two = git(&["rev-parse", "HEAD"]);
        git(&["switch", "-q", "-c", "side", &one]);
        git(&["commit", "-q", "--allow-empty", "-m", "elsewhere"]);
        let side = git(&["rev-parse", "HEAD"]);

        let lost = |base: &str, tip: &str| lost_base(&mut Ctx::git(&repo), "j", base, tip);
        assert_eq!(lost(&one, &two), None, "a descendant");
        assert_eq!(lost(&two, &two), None, "the base itself");
        let why = lost(&two, &side).expect("a branch from before the base");
        assert!(why.contains(&side[..12]) && why.contains(&two[..12]) && why.contains("ancestor"), "{why}");
        assert!(lost(&two, &one).is_some(), "the base's own parent");
        assert!(lost(&"0".repeat(40), &two).is_some(), "a base git does not have");
    }
}
