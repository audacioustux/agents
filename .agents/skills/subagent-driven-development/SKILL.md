---
name: subagent-driven-development
description: Use when executing a written implementation plan and subagents are available - dispatches one subagent per task with curated context, then reviews each before integrating. Without subagents, use `executing-plans`.
uses:
  - name: writing-plans
    source: audacioustux/agents
  - name: executing-plans
    source: audacioustux/agents
  - name: using-git-worktrees
    source: audacioustux/agents
  - name: finishing-a-development-branch
    source: audacioustux/agents
  - name: requesting-code-review
    source: audacioustux/agents
  - name: test-driven-development
    source: audacioustux/agents
  - name: systematic-debugging
    source: audacioustux/agents
---

# Subagent-Driven Development

Execute plan by dispatching fresh subagent per task, with two-stage review after each: spec compliance review first, then code quality review.

**Fresh context:** Give each worker the task and the context it needs, not your session history. Check what the reviewer actually inherits. A new worker with the implementation discussion already loaded is not independent. If you can't get a fresh reviewer, hand the brief to an independent person or a clean session and keep the review pending.

**Continuous execution:** Do not pause to check in with your human partner between tasks. Execute all tasks from the plan without stopping. The only reasons to stop are: BLOCKED status you cannot resolve, ambiguity that genuinely prevents progress, or all tasks complete. "Should I continue?" prompts and progress summaries waste their time — they asked you to execute the plan, so execute it.

## When to use

```mermaid
flowchart TD
    N1{"Have implementation plan?"} -->|"yes"| N2{"Tasks mostly independent?"}
    N1 -->|"no"| N3["Manual execution or brainstorm first"]
    N2 -->|"yes"| N4{"Subagents available?"}
    N2 -->|"no - tightly coupled"| N3
    N4 -->|"yes"| N5["subagent-driven-development"]
    N4 -->|"no"| N6["`executing-plans`"]
```

**vs. Executing Plans (no subagents available):** same session, no context pollution, two-stage review after each task, no human-in-loop between tasks.

The full comparison, including what this costs — more invocations per task, more controller prep, extra review iterations — is in `references/why-subagents.md`.

## The Process

### Track progress in a file, not only in memory

Conversation memory does not survive compaction. A controller that loses its
place re-dispatches work that already finished — the most expensive failure this
process has, because every re-run looks like normal progress.

Keep a ledger beside the plan and append to it as you go, one line per event:

```
Task 3: base 8b64b0d94e9e66981882bc5522f0d3bc8648b20d
Task 3: fix round 2
Task 3: minor (deferred): error message says "id" where the field is "key"
Task 3: complete
```

On resume, read it before dispatching anything. A task with a `complete` line is
done — start at the first task without one. A task whose last line is a fix round
tells you both that it is mid-loop and which round it reached, so you resume the
loop at the next round rather than restarting the task or exceeding the cap.

Before dispatch, record the implementation checkout's base in the ledger
(`git -C "${worktree:?}" rev-parse --verify 'HEAD^{commit}'`). For each delivery
and fix round, record the implementer's full `delivered_tip` or frozen patch
against that base. Every review needs the original base, and
it cannot be recovered afterwards: `HEAD~1` is wrong for any task that landed as
more than one commit, and reconstructing it from log messages breaks on a
reword. See `requesting-code-review` for what the reviewer does with it.

```mermaid
flowchart TD
    subgraph per_task["Per Task"]
        N1["Dispatch implementer subagent (./prompts/implementer.md)"]
        N2{"Implementer subagent asks questions?"}
        N3["Answer questions, provide context"]
        N4["Implementer subagent implements, tests, commits, self-reviews"]
        N5["Dispatch spec reviewer subagent (./prompts/spec-reviewer.md)"]
        N6{"Spec reviewer subagent confirms code matches spec?"}
        N7["Implementer subagent fixes spec gaps"]
        S["Recheck spec fixes only"]
        Q["Recheck quality fixes only"]
        N8["Dispatch code quality reviewer subagent (./prompts/code-quality-reviewer.md)"]
        N9{"Code quality reviewer subagent approves?"}
        N10["Implementer subagent fixes quality issues"]
        N11["Mark task complete in the progress record"]
        N12["Read plan, extract all tasks with full text, note context, open a progress record"]
        N13{"More tasks remain?"}
        N14["Dispatch final code reviewer subagent for entire implementation"]
        N15["Use `finishing-a-development-branch`"]
    end
    N12 --> N1
    N1 --> N2
    N2 -->|"yes"| N3
    N3 --> N1
    N2 -->|"no"| N4
    N4 --> N5
    N5 --> N6
    N6 -->|"no"| N7
    N7 --> S --> N6
    N6 -->|"yes"| N8
    N8 --> N9
    N9 -->|"no"| N10
    N10 --> Q --> N9
    N9 -->|"yes"| N11
    N11 --> N13
    N13 -->|"yes"| N1
    N13 -->|"no"| N14
    N14 --> N15
    style N15 fill:#d4edda
```

## Model Selection

Use the least powerful model that can handle each role to conserve cost and increase speed.

**Mechanical implementation tasks** (isolated functions, clear specs, 1-2 files): use a fast, cheap model. Most implementation tasks are mechanical when the plan is well-specified.

**Integration and judgment tasks** (multi-file coordination, pattern matching, debugging): use a standard model.

**Architecture, design, and review tasks**: use the most capable available model.

**Task complexity signals:**
- Touches 1-2 files with a complete spec → cheap model
- Touches multiple files with integration concerns → standard model
- Requires design judgment or broad codebase understanding → most capable model

Name the model on every dispatch that supports selection. Otherwise the default
may inherit the controller's model and defeat the tiering. If the model isn't
disclosed, don't guess its name.

## Handling Implementer Status

Implementer subagents report one of four statuses. Handle each appropriately:

**DONE:** Proceed to spec compliance review.

**DONE_WITH_CONCERNS:** The implementer completed the work but flagged doubts. Read the concerns before proceeding. If the concerns are about correctness or scope, address them before review. If they're observations (e.g., "this file is getting large"), note them and proceed to review.

Two concerns of the same shape from unrelated tasks — a parameter the plan did
not anticipate, a special-case branch, an escape hatch around a type — are the
plan's shape failing, not the tasks. Stop dispatching and treat it as BLOCKED
item 4 below. This is the same signal `systematic-debugging` reads after three
failed fixes on one bug, arriving through implementers instead of through fixes.

**NEEDS_CONTEXT:** The implementer needs information that wasn't provided. Provide the missing context and re-dispatch.

**BLOCKED:** The implementer cannot complete the task. Assess the blocker:
1. If it's a context problem, provide more context and re-dispatch with the same model
2. If the task requires more reasoning, re-dispatch with a more capable model
3. If the task is too large, break it into smaller pieces
4. If the plan itself is wrong, escalate to the human

**Never** ignore an escalation or force the same model to retry without changes. If the implementer said it's stuck, something needs to change.

## Prompt Templates

- `./prompts/implementer.md` - Dispatch implementer subagent
- `./prompts/spec-reviewer.md` - Dispatch spec compliance reviewer subagent
- `./prompts/code-quality-reviewer.md` - Dispatch code quality reviewer subagent

## Example Workflow

An end-to-end run: dispatch, review, integrate. See `examples/full-workflow.md`.

## Red Flags

**Never:**
- Start implementation on main/master branch without explicit user consent
- Skip reviews (spec compliance OR code quality)
- Proceed with unfixed issues
- Dispatch multiple implementation subagents in parallel (conflicts)
- Make subagent read plan file (provide full text instead)
- Skip scene-setting context (subagent needs to understand where task fits)
- Ignore subagent questions (answer before letting them proceed)
- Accept "close enough" on spec compliance (spec reviewer found issues = not done)
- Skip review loops (reviewer found issues = implementer fixes = review again)
- Let implementer self-review replace actual review (both are needed)
- **Start code quality review before spec compliance is ✅** (wrong order)
- Move to next task while either review has open issues — unless you have hit the five-round cap and adjudicated each remaining finding yourself, which is a decision you record, not a silent carry-over

**If subagent asks questions:**
- Answer clearly and completely
- Provide additional context if needed
- Don't rush them into implementation

A missing report, a verdict on the wrong snapshot or a **Review incomplete**
result leaves that stage pending. Supply the missing inputs and finish the
review. This isn't an implementation fix round.

**If reviewer finds issues:**

A fix round is one fix dispatch plus one scoped re-review. Cap it at five rounds
per task. "Repeat until approved" is not a terminating condition — a loop with no
exit keeps dispatching against a task that has stopped converging, and the cost
is invisible because each round looks like progress.

**Fix-round brief (both stages).** Replace the initial template with this:

> Review only the attached fix delta from the previous delivered tip to the
> new tip (or the difference between the two frozen snapshots). For each
> supplied open finding, use its requirement and the new evidence to return
> Addressed, Not addressed, or Incomplete with the missing evidence. Identify
> any new breakage caused by the fix, including in callers. Do not reopen
> unrelated code. Verify and return both endpoint IDs (full commits or
> frozen-patch digests) with your overall verdict. If any required check lacks
> evidence for the new snapshot, return Review incomplete even if all
> original findings are addressed.

Supply the exact endpoints, read-only access to the delivered snapshots,
the open findings with their requirements, the delta and required check
evidence for the new delivery. If you can't isolate the delta or match both
returned IDs, keep the round pending. Never substitute the original task range.

If round five still leaves findings open, stop dispatching and adjudicate each
one yourself. Rounds four and five are worth a fresh implementer on a more
capable model — the same one failing twice more rarely converges.

Record Minor findings in the ledger rather than carrying them in the fix loop.
The final whole-branch review is **not a fix round**. Give the reviewer the
requirements, full change and check evidence without the ledger or earlier
verdicts. Only after the reviewer returns an independent assessment, send the
deferred findings for reconciliation and record the disposition of each.

**If subagent fails task:**
- Dispatch fix subagent with specific instructions
- Don't try to fix manually (context pollution)

## Integration

**Workflow skills this one hands off to.** None is required to be installed; each line states what to do when it is absent.
- **`using-git-worktrees`** - Ensures isolated workspace (creates one or verifies existing); if not installed, work in the current checkout and say so before dispatching the first subagent
- **`writing-plans`** - Creates the plan this skill executes; if not installed, the plan file you were given is the input — execute it as written
- **`requesting-code-review`** - If absent, supply the requirements, exact snapshot and required check evidence. Ask for findings with impact and file:line citations; withhold approval for missing evidence.
- **`finishing-a-development-branch`** - If absent, present the verified result and landing options. Do not infer permission to merge, publish or remove a worktree.

**Subagents should use:**
- **`test-driven-development`** - Subagents follow TDD for each task

**Alternative workflow:**
- **`executing-plans`** - Use where subagents are unavailable; it executes the same plan inline
