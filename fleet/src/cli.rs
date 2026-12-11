//! The command line: every subcommand and argument `fleet` takes. Parsing only; `commands` acts.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::job::Event;
use crate::review::{Tier, Verdict};

#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Cli {
    /// The config; `~` is the caller's home.
    #[arg(long, global = true, default_value = "~/fleet/fleet.toml")]
    pub config: String,
    #[command(subcommand)]
    pub command: Cmd,
}

#[derive(Debug, Subcommand)]
pub enum Cmd {
    /// Check the config and say every problem.
    Check,
    /// Each project's jobs and each account's room.
    Status,
    /// Read every account's meters (cached for `quota.cache_secs` unless --refresh).
    Quota {
        #[arg(long)]
        refresh: bool,
    },
    /// Create, move or list jobs.
    Job {
        #[command(subcommand)]
        what: JobCmd,
    },
    /// Pick the manager project for a planned job. Prints the decision; --record also moves the job.
    Dispatch {
        id: String,
        #[arg(long)]
        record: bool,
    },
    /// Compare each project's main with the train's last gated commit; exit 2 on a new alarm.
    WatchMain,
    /// Record the commit the train just gated and pushed, so the main alarm stays quiet for it.
    Gated { project: String, commit: String },
    /// Write each bridge's settings and systemd unit under --out, and list what changed.
    Setup {
        #[arg(long, default_value = "~/fleet")]
        out: String,
        /// The directory holding socat (on NixOS: `nix build --print-out-paths nixpkgs#socat`/bin).
        #[arg(long)]
        socat_dir: Option<PathBuf>,
        /// Show what would change without writing.
        #[arg(long)]
        dry_run: bool,
    },
    /// The next review step for a job's pull request: the tier its diff needs, whether the evidence
    /// holds, and who looks next. No model's verdict accepts anything on its own.
    Review(ReviewArgs),
    /// After a spot check disagreed: send this path prefix (or `kind:<kind>`) to the strong tier for good.
    Promote { what: String },
    /// The daily digest, printed. Jobs that landed or failed since the last digest are named once.
    Digest,
    /// Check the laptop: config, accounts, checkouts, state, socat, the bridges' units.
    Doctor {
        #[arg(long)]
        socat_dir: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum JobCmd {
    /// A planned job for an issue.
    New {
        id: String,
        #[arg(long)]
        project: String,
        #[arg(long)]
        issue: u64,
        /// The job kind, which picks the model from the project's `models`.
        #[arg(long)]
        kind: Option<String>,
    },
    /// Apply an event: started, pr-opened, check-failed, check-passed, approved, sent-back, landed,
    /// cancel, or fail:<reason>.
    Move {
        id: String,
        event: Event,
        #[arg(long)]
        pr: Option<u64>,
    },
    List,
}

#[derive(Debug, Args)]
pub struct ReviewArgs {
    pub id: String,
    /// Changed paths, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub paths: Vec<String>,
    #[arg(long)]
    pub lines: u32,
    /// A test failed before the change and passes after it.
    #[arg(long)]
    pub fail_first: bool,
    #[arg(long)]
    pub green: bool,
    /// Every changed file is one the brief named.
    #[arg(long)]
    pub in_scope: bool,
    /// Which tier reviewed it, if one did.
    #[arg(long, value_enum)]
    pub reviewed_by: Option<Tier>,
    /// That review's word.
    #[arg(long, value_enum)]
    pub verdict: Option<Verdict>,
}
