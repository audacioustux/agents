---
name: dispatching-parallel-agents
description: Use when facing 2+ independent problems — unrelated test failures, separate broken subsystems, parallel investigations — that can be worked concurrently. Not for executing a written implementation plan.
uses:
  - name: subagent-driven-development
    source: audacioustux/agents
  - name: verifying-before-completion
    source: audacioustux/agents
---

# Dispatching Parallel Agents

> Executing a written implementation plan task-by-task is a different job — that is `subagent-driven-development`, if installed.

## Overview

Give each investigator a self-contained brief, not your session history. Don't assume the tool isolates either context or files.

When you have multiple unrelated failures (different test files, different subsystems, different bugs), investigating them sequentially wastes time. Each investigation is independent and can happen in parallel.

**Core principle:** Dispatch one agent per independent problem domain. Let them work concurrently.

## When to use

```mermaid
flowchart TD
    N1{"Multiple failures?"} -->|"yes"| N2{"Are they independent?"}
    N2 -->|"no - related"| N3["Single agent investigates all"]
    N2 -->|"yes"| N4{"Can they work in parallel?"}
    N4 -->|"yes"| N5["Parallel dispatch"]
    N4 -->|"no - shared state"| N6["Partition ownership,<br/>else sequential"]
    N5 --> N7["One agent per problem domain"]
```

**Use when:**
- 2+ test files failing with different root causes
- Multiple subsystems broken independently
- Each problem can be understood without context from others
- No shared state between investigations

**Don't use when:**
- Failures are related (fix one might fix others)
- Need to understand full system state
- Agents would interfere with each other

## The Pattern

### 1. Identify Independent Domains

Group failures by what's broken:
- File A tests: Tool approval flow
- File B tests: Batch completion behavior
- File C tests: Abort functionality

Each domain is independent - fixing tool approval doesn't affect abort tests.

### 2. Create Focused Agent Tasks

Each agent gets:
- **Specific scope:** One test file or subsystem
- **Clear goal:** Make these tests pass
- **Ownership:** Which files, fixtures and checks it owns; who integrates
- **Expected output:** Root cause, changes, remaining risks and evidence for any checks run (candidate, inputs, command and output or log link)

**Disjoint files don't isolate Git.** In a shared checkout, workers leave the index, `HEAD` and refs alone: no staging, commits, switches, resets, stashes or cleanup. Keep broad formatters and tests that rewrite shared fixtures out too. Use separate authorized workspaces for independent commits, or serialize mutations under one authorized owner. Even linked worktrees share most refs, including the stash.

### 3. Dispatch in Parallel

Launch independent briefs together, without waiting between launches. If delegation isn't available, handle the scopes sequentially.

### 4. Review and Integrate

1. Wait for all writers. Compare reports with actual changes; resolve overlaps and incompatible assumptions.
2. Have one owner integrate the changes **before** checking the combined behavior. A pass on each worker's snapshot doesn't test the join.
3. Give final verification one owner. Use `verifying-before-completion` if available; otherwise inspect results for the exact joined candidate and inputs, then run only missing required gates and the smallest checks covering affected callers and interactions. Don't assign the same suite to every worker or repeat covered checks at handoff.

## Agent Prompt Structure

Good agent prompts are:
1. **Focused** - One clear problem domain
2. **Self-contained** - All context needed to understand the problem
3. **Specific about output** - What should the agent return?

```markdown
Fix the 3 failing tests in src/agents/agent-tool-abort.test.ts:

1. "should abort tool with partial output capture" - expects 'interrupted at' in message
2. "should handle mixed completed and aborted tools" - fast tool aborted instead of completed
3. "should properly track pendingToolCount" - expects 3 results but gets 0

These are timing/race condition issues. Your task:

1. Read the test file and understand what each test verifies
2. Identify root cause - timing issues or actual bugs?
3. Fix by:
   - Replacing arbitrary timeouts with event-based waiting
   - Fixing bugs in abort implementation if found
   - Adjusting test expectations if testing changed behavior

Do NOT just increase timeouts - find the real issue.

Own only the abort path and its focused tests. Leave combined verification
and Git operations to the integrator. Return the cause, edits, open risks,
and any test command and log tied to your snapshot and inputs.
```

## Topology

These hold at any depth, and they are what let a fan-out converge without a
coordinator.

**The dispatcher does not also do the work.** Splitting scopes, reading results,
and deciding what comes next is one job; editing files is another. A dispatcher
that starts fixing something itself stops reading incoming results, and the
agents it launched drift or duplicate work. If you feel the urge to fix it
yourself, dispatch it as one more task.

**Agents do not talk sideways.** Each gets one scope and reports once, upward.
Sibling-to-sibling messaging reintroduces the coordination cost that fanning out
was meant to avoid, and makes any failure ambiguous — you can no longer tell
whether an agent was wrong or was told something wrong.

**Delegation is recursive.** An agent whose slice turns out to hold independent
parts can fan out over them itself and return one aggregated result. The rules
above apply unchanged at that level: you still see one result from one agent,
and you do not need to know it split the work.

**A late result reopens the plan.** Treat "done" as your decision to stop
dispatching, not as a state the agents reach. A result that lands after you
thought you were finished is information, not noise.

## Common Mistakes

**❌ Too broad:** "Fix all the tests" - agent gets lost
**✅ Specific:** "Fix agent-tool-abort.test.ts" - focused scope

**❌ No context:** "Fix the race condition" - agent doesn't know where
**✅ Context:** Paste the error messages and test names

**❌ No constraints:** Agent might refactor everything
**✅ Constraints:** "Do NOT change production code" or "Fix tests only"

**❌ Vague output:** "Fix it" - you don't know what changed
**✅ Specific:** "Return summary of root cause and changes"

## When NOT to use

**Related failures:** Fixing one might fix others - investigate together first
**Need full context:** Understanding requires seeing entire system
**Exploratory debugging:** You don't know what's broken yet
**Shared state:** Agents would interfere (editing same files, using same resources). Before falling back to sequential, try removing the sharing: give each agent its own file, key, or workspace and merge at the read boundary. Two agents writing separate fields into one state file is still shared mutation; two files is not. Serialize only where a single writer is a real invariant, and do it structurally — a lock, a sequential phase, one owning agent. "Do not touch X" in a prompt is not concurrency control; it is a request.
**A deterministic lever exists:** A codemod, query, or script answers it exactly. Fan-out costs more and returns judgement where a tool returns a fact.

## Real Example from Session

**Scenario:** 6 test failures across 3 files after major refactoring

**Failures:**
- agent-tool-abort.test.ts: 3 failures (timing issues)
- batch-completion-behavior.test.ts: 2 failures (tools not executing)
- tool-approval-race-conditions.test.ts: 1 failure (execution count = 0)

**Decision:** Independent domains - abort logic separate from batch completion separate from race conditions

**Dispatch:**
```
Agent 1 → Fix agent-tool-abort.test.ts
Agent 2 → Fix batch-completion-behavior.test.ts
Agent 3 → Fix tool-approval-race-conditions.test.ts
```

**Results:**
- Agent 1: Replaced timeouts with event-based waiting
- Agent 2: Fixed event structure bug (threadId in wrong place)
- Agent 3: Added wait for async tool execution to complete

**Integration:** Check the three paths together, including how an abort during tool approval affects batch completion.
