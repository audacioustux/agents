//! `fleet`: the laptop's side of running coding work as Claude project threads. It dispatches by
//! quota and caps, keeps each job's state machine, watches main, renders the sandboxed bridges'
//! services, and writes the daily digest. It starts no Claude session of its own beyond the
//! `/usage` read, and it never starts, stops or enables a service.

mod cli;
mod clock;
mod commands;
mod config;
mod digest;
mod dispatch;
mod job;
mod mainwatch;
mod quota;
mod review;
mod setup;
mod store;
mod system;

use std::process::ExitCode;

use anyhow::Result;
use clap::Parser as _;

use crate::cli::{Cli, Cmd};
use crate::commands::Ctx;
use crate::config::expand;

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("fleet: {e:#}");
            ExitCode::FAILURE
        },
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let home = system::home()?;
    let config = expand(&cli.config, &home);
    let ctx = || Ctx::load(&config, home.clone());
    match cli.command {
        Cmd::Check => commands::check(&config),
        Cmd::Status => commands::status(&ctx()?),
        Cmd::Quota { refresh } => commands::quota(&ctx()?, refresh),
        Cmd::Job { what } => commands::job(&ctx()?, what),
        Cmd::Dispatch { id, record } => commands::dispatch(&ctx()?, &id, record),
        Cmd::WatchMain => commands::watch_main(&ctx()?),
        Cmd::Gated { project, commit } => commands::gated(&ctx()?, &project, &commit),
        Cmd::Setup { out, socat_dir, dry_run } => {
            commands::setup(&ctx()?, &out, socat_dir.as_deref(), dry_run)
        },
        Cmd::Review(args) => commands::review(&ctx()?, args),
        Cmd::Promote { what } => commands::promote(&ctx()?, what),
        Cmd::Digest => commands::digest(&ctx()?),
        Cmd::Doctor { socat_dir } => Ok(commands::doctor(&ctx()?, socat_dir.as_deref())),
    }
}
