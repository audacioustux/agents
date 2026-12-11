//! The main alarm. Nothing on a free GitHub plan stops a push to main, so the laptop watches it:
//! a tip that is not the train's last gated commit is an alarm, raised once per tip.

/// The commit `git ls-remote <repo> refs/heads/main` printed, if it printed one.
pub fn tip_from_ls_remote(out: &str) -> Option<&str> {
    out.lines().find_map(|l| {
        let (sha, name) = l.split_once('\t')?;
        (name.trim() == "refs/heads/main"
            && sha.len() >= 40
            && sha.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(sha)
    })
}

/// A commit's first twelve characters, as people read it; the whole of anything shorter, or of
/// anything that is not a plain hex id (`fleet gated` takes the commit as typed).
pub fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

/// What one look at main found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Main is where the train left it.
    Quiet,
    /// Main moved, but this tip was already reported.
    Reported,
    /// Main moved outside the train: say so.
    Alarm(String),
    /// The train has gated nothing yet, so there is nothing to hold main to. Telling the lead to
    /// revert a main that may be healthy would be worse than staying quiet.
    NoBaseline,
}

/// Judge `tip` against the train's last gated commit and the last tip already alarmed on.
pub fn judge(project: &str, tip: &str, gated: Option<&str>, alarmed: Option<&str>) -> Verdict {
    let Some(gated) = gated else { return Verdict::NoBaseline };
    if gated == tip {
        Verdict::Quiet
    } else if alarmed == Some(tip) {
        Verdict::Reported
    } else {
        Verdict::Alarm(format!(
            "{project}: main is at {}, which the train did not ship (the train gated {}); the lead reverts it",
            short(tip),
            short(gated)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "51f647463501e52aa39cd5d04899ca0c4b695d00";
    const B: &str = "0b68d6274b55a87607f9abae1b617ddf5bd52d34";

    #[test]
    fn reads_mains_tip() {
        let out = format!("{B}\trefs/heads/claude/x\n{A}\trefs/heads/main\n");
        assert_eq!(tip_from_ls_remote(&out), Some(A));
        assert_eq!(tip_from_ls_remote("fatal: could not read\n"), None);
    }

    #[test]
    fn alarms_once_per_foreign_tip() {
        assert_eq!(judge("optics", A, Some(A), None), Verdict::Quiet);
        let Verdict::Alarm(msg) = judge("optics", B, Some(A), None) else { panic!("should alarm") };
        assert_eq!(
            msg,
            "optics: main is at 0b68d6274b55, which the train did not ship (the train gated 51f647463501); the lead reverts it"
        );
        assert_eq!(judge("optics", B, Some(A), Some(B)), Verdict::Reported);
    }

    #[test]
    fn nothing_gated_yet_raises_nothing() {
        assert_eq!(judge("optics", A, None, None), Verdict::NoBaseline);
    }

    #[test]
    fn a_short_commit_never_splits_a_character() {
        assert_eq!(short(A), "51f647463501");
        assert_eq!(short("abc"), "abc");
        assert_eq!(short("aééééééé"), "aééééééé", "byte 12 is inside a character");
    }
}
