//! `fleet review` and `fleet promote`: the next review step for a pull request, and the spot
//! checks' promotions.

use std::process::ExitCode;

use anyhow::{Context as _, Result};

use super::Ctx;
use crate::cli::ReviewArgs;
use crate::review::{self, Diff, Evidence, Next};

pub fn review(ctx: &Ctx, args: ReviewArgs) -> Result<ExitCode> {
    let ReviewArgs { id, paths, lines, fail_first, green, in_scope, reviewed_by, verdict } = args;
    let j = ctx.store.job(&id)?.with_context(|| format!("no job {id}"))?;
    let p = ctx.project(&j.project)?;
    let diff = Diff { paths: &paths, lines, kind: j.kind.as_deref() };
    let (tier, why) =
        review::tier(&diff, &ctx.config.review, &p.project.risky_paths, &ctx.store.promoted()?);
    let evidence = Evidence { fail_first, check_green: green, in_scope };
    let sampled = review::sampled(&id, ctx.config.review.sample_one_in);

    println!("{id}: {tier} tier{}", why.map(|w| format!(" ({w})")).unwrap_or_default());
    match review::next(evidence, tier, reviewed_by, verdict, sampled) {
        Next::SendBack(reasons) => println!("send back: {}", reasons.join("; ")),
        Next::StrongReview(why) => println!("strong review: {why}"),
        Next::ToLead => println!("to the lead"),
    }
    Ok(ExitCode::SUCCESS)
}

pub fn promote(ctx: &Ctx, what: String) -> Result<ExitCode> {
    ctx.store.promote(what)?;
    Ok(ExitCode::SUCCESS)
}
