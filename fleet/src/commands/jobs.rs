//! `fleet job` and `fleet dispatch`: a job's moves through its state machine.

use std::process::ExitCode;

use anyhow::{Context as _, Result, bail};

use super::Ctx;
use crate::cli::JobCmd;
use crate::clock;
use crate::dispatch::{self, Decision, Pick};
use crate::job::{Event, Job};

/// Red checks a thread gets before its job fails back to the lead.
const MAX_ROUNDS: u32 = 3;

/// Exit code for a job that may not start yet.
const WAITS: u8 = 3;

pub fn job(ctx: &Ctx, what: JobCmd) -> Result<ExitCode> {
    match what {
        JobCmd::New { id, project, issue, kind } => {
            ctx.project(&project)?;
            if ctx.store.job(&id)?.is_some() {
                bail!("job {id} exists");
            }
            let j = Job { kind, ..Job::new(id, project, issue) };
            ctx.store.save_job(&j)?;
            println!("{}: planned", j.id);
        },
        JobCmd::Move { id, event, pr } => {
            let mut j = ctx.store.job(&id)?.with_context(|| format!("no job {id}"))?;
            if event == Event::Dispatch {
                bail!("dispatch through `fleet dispatch {id} --record`, which picks the account");
            }
            j.apply(&event, MAX_ROUNDS, clock::now())?;
            j.pr = pr.or(j.pr);
            ctx.store.save_job(&j)?;
            println!("{}: {}", j.id, j.state);
        },
        JobCmd::List => {
            for j in ctx.store.jobs()? {
                println!("{} {} #{}: {}", j.id, j.project, j.issue, j.state);
            }
        },
    }
    Ok(ExitCode::SUCCESS)
}

/// `fleet dispatch`: the manager project furthest under its pace (or the one holding the issue's
/// context, when it is close enough), or why the job waits (exit 3).
pub fn dispatch(ctx: &Ctx, id: &str, record: bool) -> Result<ExitCode> {
    let mut j = ctx.store.job(id)?.with_context(|| format!("no job {id}"))?;
    let jobs = ctx.store.jobs()?;
    let readings = ctx.readings(false)?;
    match dispatch::decide(&ctx.config, &j, &jobs, &readings, clock::now()) {
        Decision::Go { seat, model, standing, pick } => {
            let on_model = model.map(|m| format!(", model {m}")).unwrap_or_default();
            let why = match pick {
                Pick::Kept => "it holds the issue's context",
                Pick::OnPace => "furthest under its pace",
                Pick::MostRoom => "every account is over its pace; most room",
            };
            let points = (standing.headroom * 100.0).abs();
            let side = if standing.on_pace() { "under" } else { "over" };
            println!(
                "{id}: {} project {}, {why}: {points:.0} points {side} pace, {:.0}% room{on_model}",
                seat.account,
                seat.project,
                standing.room * 100.0
            );
            if record {
                j.apply(&Event::Dispatch, MAX_ROUNDS, clock::now())?;
                j.account = Some(seat.account.clone());
                j.model = model.map(str::to_owned);
                ctx.store.save_job(&j)?;
            }
            Ok(ExitCode::SUCCESS)
        },
        Decision::Wait { reasons } => {
            println!("{id}: waits");
            for r in reasons {
                println!("  {r}");
            }
            Ok(ExitCode::from(WAITS))
        },
    }
}
