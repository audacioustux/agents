//! `fleet digest`: the daily message, and the record of which ended jobs it has named.

use std::collections::BTreeMap;
use std::process::ExitCode;

use anyhow::Result;

use super::Ctx;
use crate::clock;
use crate::digest::Digest;
use crate::job::State;
use crate::mainwatch;

pub fn digest(ctx: &Ctx) -> Result<ExitCode> {
    let jobs = ctx.store.jobs()?;
    let mut reported = ctx.store.reported()?;
    let since: Vec<String> = jobs
        .iter()
        .filter(|j| {
            matches!(j.state, State::Landed | State::Failed { .. }) && !reported.contains(&j.id)
        })
        .map(|j| j.id.clone())
        .collect();
    let mut alarms = BTreeMap::new();
    for p in ctx.config.active() {
        if let Some(tip) = ctx.store.alarmed(p.name)?
            && ctx.store.gated(p.name)?.as_deref() != Some(tip.as_str())
        {
            alarms.insert(p.name, format!("main at {}", mainwatch::short(&tip)));
        }
    }
    let readings = ctx.readings(false)?;
    let date = clock::utc_date(clock::now());
    let digest = Digest {
        date: &date,
        projects: ctx.config.active().map(|p| p.name).collect(),
        jobs: &jobs,
        since: &since,
        readings: &readings,
        alarms,
    };
    print!("{digest}");
    reported.extend(since);
    ctx.store.set_reported(&reported)?;
    Ok(ExitCode::SUCCESS)
}
