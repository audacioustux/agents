//! `fleet gated` and `fleet watch-main`: the train's record of what it shipped, and the alarm for
//! anything else on main.

use std::process::ExitCode;

use anyhow::Result;

use super::Ctx;
use crate::config::expand;
use crate::mainwatch::{self, Verdict};
use crate::system;

/// Exit code when a new alarm was raised.
const ALARMED: u8 = 2;

pub fn gated(ctx: &Ctx, project: &str, commit: &str) -> Result<ExitCode> {
    ctx.project(project)?;
    ctx.store.set_gated(project, commit)?;
    Ok(ExitCode::SUCCESS)
}

pub fn watch_main(ctx: &Ctx) -> Result<ExitCode> {
    let mut raised = false;
    for p in ctx.config.active() {
        let Some(local) = &p.project.local else { continue };
        let out = system::ls_remote_main(&expand(local, &ctx.home))?;
        let listing = String::from_utf8_lossy(&out.stdout);
        let Some(tip) = mainwatch::tip_from_ls_remote(&listing) else {
            eprintln!(
                "{}: could not read main ({})",
                p.name,
                String::from_utf8_lossy(&out.stderr).trim()
            );
            continue;
        };
        let gated = ctx.store.gated(p.name)?;
        let alarmed = ctx.store.alarmed(p.name)?;
        match mainwatch::judge(p.name, tip, gated.as_deref(), alarmed.as_deref()) {
            Verdict::Quiet | Verdict::Reported => {},
            Verdict::NoBaseline => eprintln!(
                "{}: no gated commit on record, so main is not watched; once it is known good: fleet gated {} {tip}",
                p.name, p.name
            ),
            Verdict::Alarm(message) => {
                println!("{message}");
                system::ring(&ctx.config.alarm.command, &message);
                ctx.store.set_alarmed(p.name, tip)?;
                raised = true;
            },
        }
    }
    Ok(if raised { ExitCode::from(ALARMED) } else { ExitCode::SUCCESS })
}
