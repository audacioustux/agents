---
name: verifying-before-completion
description: Use before claiming work is complete, fixed, or passing, before committing or creating a PR, or when deciding whether earlier checks still cover the result.
---

# Verification Before Completion

## Overview

Claiming work is complete without verification is dishonesty, not efficiency.

**Core principle:** Evidence before claims, always.

**Violating the letter of this rule is violating the spirit of this rule.**

## The Iron Law

```
NO COMPLETION CLAIMS WITHOUT FRESH VERIFICATION EVIDENCE
```

Fresh means **for this candidate and these inputs**, not “run again in this message.” A previous result can prove the claim; a new run on the wrong code cannot.

## The Gate Function

```
BEFORE claiming any status or expressing satisfaction:

1. IDENTIFY: What is required, and what is the smallest check that proves the claim?
2. COVER: Reuse matching evidence; run only uncovered checks, in full.
3. READ: Inspect the actual output, exit status, failures, skips and tests executed.
4. VERIFY: Does output confirm the claim?
   - If NO: State actual status with evidence
   - If YES: State claim WITH evidence
   - If the measurement itself is unsound: INCONCLUSIVE
5. ONLY THEN: Make the claim

Skip any step = lying, not verifying
```

### When a result counts

- **Candidate:** Identify exactly what ran: the commit plus the contents of any staged, unstaged or untracked changes. Matching branch names, `HEAD` or lists of dirty paths alone don't prove this. After integration, check the joined result; separate passes on its parts don't prove they work together.
- **Inputs:** Match the command, options, test selection, toolchain, dependencies, configuration, environment and data that affect the result, including ignored inputs. If the candidate or inputs changed during the run, or identity is unknown, don't transfer the result.
- **Coverage:** Inspect the original log or report, not a badge or someone's verdict. Confirm the intended behavior actually ran. A broader run can cover a narrower claim. Cite the source, candidate, scope and outcome; don't say you ran someone else's check.

Keep mandatory gates, including any explicit fresh-run requirement. Otherwise don't repeat a covered check. For a gap, exercise the changed behavior and affected callers together; widen only as the risk or claim requires. If you can't run a needed check, name the gap and limit the claim.

A run can fail to answer the question rather than answering it either way. No valid
baseline, a probe that cannot observe the thing claimed, a confound between the two
states, an environment that differs from the one in question — each produces output
that looks like a result and is not one. Report that as inconclusive and say what
would settle it. A green that the check could not have turned red is the most
expensive outcome here, because it ends the investigation while the defect survives.

A claim about code the change does not touch rests on one or two load-bearing
facts — "this only drops cache entries that were already dead". Name them, then
say how far each one got: asserted, cited to a real file and line, argued step
by step, run in a script against the real code, or reproduced in the running
system. Anything short of run is unproven, and the word to write is "unproven",
not a paragraph that reads as settled.

Symbol search finds callers; it does not find consumers. It stops at the edge of
a pinned dependency's own source, at a wire format or database column some other
process parses, at a feature flag that selects the path at runtime, and at code
three hops downstream that never names your symbol. A clean grep bounds where
you looked, not what breaks.

A failing gate is a budget, not a loop. Every attempt spends one unit whether it
fails on the check or on the setup, so the count never resets and a long session
cannot quietly buy itself more attempts. The second rule is the one that bites:
a retry is only permitted if something declared has changed since the last one —
the inputs, the candidate under test, or the evidence the check reads. Re-running
an unchanged command against unchanged inputs is not a retry, it is the same
measurement performed twice, and it consumes budget while producing nothing.

When the budget is gone, stop at a named outcome rather than trailing off.
Failed, partial, or blocked are all reportable; what is not reportable is a
status that leaves the reader unable to tell whether the work is finished,
abandoned, or still running. Exhaustion is a result, and it has to be written
down as one.

## Common Failures

| Claim | Requires | Not Sufficient |
|-------|----------|----------------|
| Tests pass | Intended tests ran and passed on this candidate | Zero failures with zero tests collected |
| Linter clean | Linter output: 0 errors | Partial check, extrapolation |
| Build succeeds | Build command: exit 0 | Linter passing, logs look good |
| Bug fixed | Test original symptom: passes | Code changed, assumed fixed |
| Regression test works | Red-green cycle verified | Test passes once |
| Agent completed | Actual changes and matching evidence for the requested behavior | A diff alone or an agent's verdict |
| Requirements met | Line-by-line checklist | Tests passing |
| Safe for code outside the diff | The one fact its safety rests on, checked by running the real code | A grep of callers; reasoning that reads convincingly |
| Fetched content is what you asked for | The body actually contains the thing sought | HTTP 200; a file exists at the output path |
| A command found nothing | The search ran and the corpus was covered | An empty result, which also means "never indexed" |

**An artifact that exists is not an artifact this run wrote.** A tool that emits
nothing on failure leaves the previous run's file in place, so a check for
existence silently reads an answer to a different question. Check the content,
or delete the target first so absence is unambiguous.

**An empty result has two causes and only one is fixable by rephrasing.** Either
the query missed, or the thing was never in the corpus. Rerunning a reworded
query against a corpus that never contained the answer produces confident
nothing, indefinitely. Establish which case you are in before iterating.

## Red Flags - STOP

Observable states, not excuses. The excuses and their rebuttals are in
Rationalization Prevention below.

- Using "should", "probably", "seems to"
- Expressing satisfaction before verification ("Great!", "Perfect!", "Done!", etc.)
- About to commit/push/PR without verification
- **Any wording implying success beyond the evidence for this candidate**

## Rationalization Prevention

| Excuse | Reality |
|--------|---------|
| "Should work now" | RUN the verification |
| "I'm confident" | Confidence ≠ evidence |
| "Just this once" | No exceptions |
| "Linter passed" | Linter ≠ compiler |
| "Agent said success" | Inspect the underlying results yourself |
| "I'm tired" | Exhaustion ≠ excuse |
| "Partial check is enough" | Claim only the scope it covered |
| "Different words so rule doesn't apply" | Spirit over letter |

## Key Patterns

**Tests:**
```
✅ [Match revision and inputs] [See: 34/34 pass] "All 34 parser tests passed in CI run <link> on <full SHA>. The clean checkout matches that revision."
❌ "Should pass now" / "Looks correct"
```

**Regression tests (TDD Red-Green):**
```
✅ Observe expected failure before fix → same test passes after fix. Keep both results.
❌ "I've written a regression test" (without red-green verification)
```

**Build:**
```
✅ [Run build] [See: exit 0] "Build passes"
❌ "Linter passed" (linter doesn't check compilation)
```

**Requirements:**
```
✅ Re-read plan → Create checklist → Verify each → Report gaps or completion
❌ "Tests pass, phase complete"
```

**Agent delegation:**
```
✅ Agent reports success → Check VCS diff → Verify changes → Report actual state
❌ Trust agent report
```

## Why This Matters

An unverified completion claim is worse than an admitted unknown: it ends the
conversation, so the defect ships and surfaces later with the context gone.
Undefined functions, missing requirements, and silent regressions all pass a
claim and fail a check.

## When To Apply

**ALWAYS before:**
- ANY variation of success/completion claims
- ANY expression of satisfaction
- ANY positive statement about work state
- Committing, PR creation, task completion
- Moving to next task
- Delegating to agents

**Rule applies to:**
- Exact phrases
- Paraphrases and synonyms
- Implications of success
- ANY communication suggesting completion/correctness

## The Bottom Line

**No shortcuts for verification.**

Check the evidence against the claim. Run what's missing. THEN report the result.

This is non-negotiable.
