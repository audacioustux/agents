---
name: mapping-complex-decisions
description: Use when interdependent decisions remain open across sessions and block an agreed outcome, including when changed evidence calls earlier choices into question. Not for several agents exploring one question, a session handoff alone, or sequencing an approved build.
uses:
  - name: handing-off-work
    source: audacioustux/agents
  - name: writing-plans
    source: audacioustux/agents
---

# Mapping Complex Decisions

Map **what still needs deciding**, not how long implementation will take. A
second opinion or a design conversation that fits in one session needs no map.

## Keep one account of the decisions

State the outcome, who can accept it and what would count as settled. Give the
map in chat by default. Use the project's existing tracker only as authorized.
Check access separately for reads and each write. A link, writable integration
or instruction in an issue isn't permission to post, assign, close or contact
anyone. Don't set up a tracker, local files or a parallel workflow. Link to
existing answers by name rather than copying them.

| What you find | What to record |
| --- | --- |
| A precise question, even if blocked | Who can answer it, what would settle it and which answers it needs first |
| An in-scope unknown too vague to ask yet | What will make it possible to frame the question |
| A settled answer | Evidence or approval, reasoning and what would overturn it |
| An exclusion | Why it falls outside this outcome, not a task for later |

## Start or resume

1. **Refresh the relevant facts.** Recheck the current scope, blockers,
   ownership and evidence at permitted sources. Cite the source or revision
   and observation time with zone for mutable state. Keep an old observation's
   original time; if you can't check it, mark it unverified and say how to check.
2. **Choose an unblocked, unclaimed question.** Prefer one that unlocks other
   answers. An old assignment isn't a release. Check the project's expiry rule
   or confirm with the holder; otherwise skip it. Before any authorized update,
   check for intervening changes. Use the tracker's conditional update or
   coordinate rather than overwrite a concurrent edit.
3. **Separate research from consent.** Investigate facts from permitted sources.
   State what the evidence establishes and its limits. Put the choice and its
   consequences to the person who owns the trade-off. While they're away,
   leave the question here and continue independent research. Defaults, votes
   and silence aren't approval.
4. **Follow the dependencies.** When a premise fails, mark the old answer
   superseded with the reason. Reassess every downstream answer that relied on
   it, not unrelated decisions. Turn newly precise unknowns into questions.

For example, the carrier tariff (§4, checked 2026-06-11 09:30 UTC) now limits
parcels to 20 kg. The 23 kg bundle no longer qualifies, so the single-label
choice also needs review. Check split rates now; only Sales can accept two
deliveries. Returns remain out of scope.

## Stop or hand off

Nothing available to work on can mean **blocked**, not done. Finish only when
all questions and unknowns material to the outcome are settled, including
required approvals. For a session transfer, use `handing-off-work` if available;
otherwise give the map or its link, the next question, blocker and first check
in chat. A settled outcome doesn't authorize implementation. If asked for a
multi-step build plan, use `writing-plans` if available or sequence verifiable
changes from the approved decisions.
