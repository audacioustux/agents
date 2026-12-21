---
name: requesting-code-review
description: Use when arranging independent review of a task, feature, selective commit or branch before publication or merge, or checking whether prior review covers the selected changes. Not for responding to reviewer feedback.
uses:
  - name: weighing-quality-dimensions
    source: audacioustux/agents
  - name: verifying-before-completion
    source: audacioustux/agents
  - name: receiving-code-review
    source: audacioustux/agents
---

# Requesting Code Review

Dispatch a code reviewer subagent to catch issues before they cascade. The reviewer gets precisely crafted context for evaluation — never your session's history. This keeps the reviewer focused on the work product, not your thought process, and preserves your own context for continued work.

**Core principle:** Review early, review often.

## When to Request Review

**Mandatory:**
- After each task in a delegated plan (the executor's independent task review counts; don't dispatch a duplicate)
- After completing major feature
- Before merge to main

**Optional but valuable:**
- When stuck (fresh perspective)
- Before refactoring (baseline check)
- After fixing complex bug

A routine, reversible edit doesn’t need a new review just because you committed
it. Follow stricter project gates. For high-risk work, challenge the design
independently **before implementation**. That does not review the finished patch.

## What will actually ship?

Inspect the exact commit selection, including deletions. Use the selective
commit draft if that’s what will be committed, not the whole working tree or
an unrelated staged diff. For example, if the draft drops a permission check
but omits its replacement, stop. Reconcile intent with the owner rather than
silently including someone else’s work. Check and review the resulting candidate.

A running advisor’s notes, a passing check or an unavailable reviewer cannot
stand in for a required fresh review. Hold publication until it happens and
blocking findings are resolved.

## How to Request

**1. Pin the review range.** Record the full base **in the implementation checkout**, before dispatch. Have the implementer return the full commit ID at delivery (`delivered_tip`), then resolve that ID, not whatever `HEAD` names later.

```bash
# Before dispatch
BASE_SHA=$(git -C "${worktree:?}" rev-parse --verify 'HEAD^{commit}')
# After delivery
HEAD_SHA=$(git -C "${worktree:?}" rev-parse --verify --end-of-options "${delivered_tip:?}^{commit}")
```

Save each result across calls. Stop on resolution errors or unexpected scope. Check ancestry and the actual changes between the IDs. For an existing PR, use its agreed review boundaries. A verdict covers only the submitted snapshot, not later commits.

Uncommitted work isn't in that range. For a snapshot review, supply a frozen patch against the recorded base including intended new files, clearly labeled in place of the Git range. Never approve an empty diff or stage or commit just to request review.

Record the base before dispatching, not after. `HEAD~1` is wrong for anything
that landed as more than one commit: it reviews the last commit and silently
hides the rest of the task. Deriving it by grepping log messages is worse — it
breaks the moment a commit is reworded or squashed, and it fails open, handing
the reviewer a narrower diff with no indication anything is missing.

**2. Dispatch code reviewer subagent:**

Dispatch a general-purpose subagent, filling the template at `prompts/code-reviewer.md`. Where subagents are unavailable, the template is still the brief — hand it to a person, or to a second session.

Send a read-only review brief with the full IDs and existing check evidence. Use `verifying-before-completion` if available; otherwise match the original output to the exact candidate, command and inputs. Mark gaps rather than asking the reviewer to repeat tests. Give each reviewer the full assigned scope; reviewers don't recruit more reviewers.

**Order the change for reading, not for the file tree.** Alphabetical order puts
a generated file above the one behavior actually changed in. Lead with core
logic — new behavior, algorithm and state changes, API surface — then the wiring
that connects it. List mechanical churn last in the overview, but keep the full
diff accessible. Generated expectations can change what counts as a pass.

Where a core change is dense — nested conditions, a state machine, retry and
backoff — put a few lines of pseudocode beside it, stripped of syntax and error
handling, so the reviewer can confirm the intent before reading the code. Only
where the diff is genuinely hard to scan; a straightforward change does not need
a second description of itself.

**Have the reviewer sweep the quality dimensions.** For a change that makes a technical decision, point the reviewer at the `weighing-quality-dimensions` skill if available, which owns the sweep; otherwise ask it to report each quality the change makes worse without saying so.

**Placeholders:**
- `{DESCRIPTION}` - Neutral task summary from the requirements; label any implementation claims as unverified
- `{PLAN_OR_REQUIREMENTS}` - Requirements text or a revision-pinned reference
- `{BASE_SHA}` - Starting commit
- `{HEAD_SHA}` or `{PATCH}` - Delivered commit or frozen patch with its identifier
- `{VERIFICATION}` - Check evidence (or what is missing)

**3. Adjudicate before assigning fixes.** Use `receiving-code-review` if available;
otherwise check each claim against the requirements, base and candidate. Keep
its source and what confirms it, disproves it or would settle it. Only then
group findings with the same cause, preserving distinct triggers. Two reports
on one line can be about different callers, only one of which reaches the bug.

Check the assessment as well as the issues. Missing evidence for a required
check on this candidate blocks approval even if the reviewer says yes. Resolve
the evidence gap before counting the review complete; don't invent a code defect.

Set priority by verified impact, not labels or votes. Keep unrelated existing
issues separate; a new path to an old bug *is* a regression. Fix Critical issues
immediately and Important ones before proceeding. Record Minor ones for later.

## Example

Task 2 adds `verifyIndex()` and `repairIndex()` in three commits. Send the saved pre-task base and the third commit, even if Task 3 has already moved the branch. Include the version of the deployment plan that governed Task 2 and the index-check log for that revision. A passing run on the later branch answers a different question.

## Integration with Workflows

**Subagent-Driven Development:**
- Review after EACH task
- Catch issues before they compound
- Fix before moving to next task

**Executing Plans:**
- Review after each task or at natural checkpoints
- Get feedback, apply, continue

**Ad-Hoc Development:**
- Review before merge
- Review when stuck

**Never pre-judge a finding in the prompt.** If your brief tells the reviewer not
to flag something, treat X as acceptable, or cap a class of issue at Minor, you
have decided the outcome and are paying for a review that can only agree with
you. Let it raise the finding and adjudicate afterwards. The phrasings to catch
in your own drafts are "do not flag", "don't treat X as a defect", "at most
Minor", and "the plan chose this" — each usually written to avoid a fix round.

**A finding the plan mandates is a decision, not a dismissal.** When the reviewer
flags something the plan explicitly required, the plan does not get to grade its
own work. Put the finding and the plan text side by side and decide which
governs — escalating if the choice is the user's. Dispatching a fix that
contradicts the plan, or waving the finding away because the plan asked for it,
both skip the decision.

**Resolve "cannot verify from diff" items yourself.** A reviewer sees the diff; a
requirement satisfied in unchanged code or spanning several tasks is outside what
it can check. Those items are not failures and do not block the rest of the
review, but each one is yours to close before the work counts as reviewed — you
hold the context the reviewer lacks. Confirm a real gap and it enters the fix
loop like any other finding.

**When earlier findings already exist:**

A reviewer that reads prior comments first anchors on them and returns a verdict on
someone else's list. Withhold earlier verdicts and findings from the first
brief. Only after the independent assessment returns, send them in a follow-up
for reconciliation. If follow-up isn't possible, reconcile them yourself and
attribute each claim.

A fix-round re-review inside a task loop is the one deliberate exception, and it
is narrow: its job is to verdict each open finding addressed or not, plus catch
new breakage caused by the fix, including in callers. Give it the list, and bound it to that
diff. Anywhere else — a re-review of the whole change after fixes, a second
opinion, a final pass before merge — point it at the current state rather than
the earlier verdict, or it grades the diff against a list instead of the code.

## Red Flags

**Never:**
- Skip review because "it's simple"
- Ignore Critical issues
- Proceed with unfixed Important issues
- Argue with valid technical feedback

**If reviewer wrong:**
- Push back with technical reasoning
- Show code/tests that prove it works
- Request clarification

See template at `prompts/code-reviewer.md`.
