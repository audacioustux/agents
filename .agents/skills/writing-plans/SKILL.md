---
name: writing-plans
description: Use when agreed requirements need a multi-step implementation plan, before touching code. Not for unresolved decisions about what to build.
uses:
  - name: mapping-complex-decisions
    source: audacioustux/agents
  - name: challenging-assumptions
    source: audacioustux/agents
  - name: brainstorming
    source: audacioustux/agents
  - name: subagent-driven-development
    source: audacioustux/agents
  - name: executing-plans
    source: audacioustux/agents
  - name: using-git-worktrees
    source: audacioustux/agents
  - name: weighing-quality-dimensions
    source: audacioustux/agents
---

# Writing Plans

## Scope Check

An implementation plan sequences verifiable changes to an agreed design. Check
that its premises still hold before turning it into tasks. Session count
alone doesn't call for a decision map. An agreed measurement can be a first
step; an undecided policy that changes the design cannot.

- For interdependent decisions still open across sessions, use
  `mapping-complex-decisions` if available; otherwise give the questions,
  dependencies and decision owners in chat. Don't turn speculative answers into
  build steps or change a tracker on the strength of a planning request.
- For a disputed premise, use `challenging-assumptions` if available or assess
  that premise directly. A second opinion alone does not require a plan.
- For a design still taking shape with its owner, use `brainstorming` if
  available or work out the open choices together before planning.

If the spec covers independent subsystems, suggest separate plans. Each should
produce working, testable software on its own.

## Not by themselves reasons to plan

Some signals look like scope but do not actually justify writing a plan. None of the following, on its own, is a reason to escalate the work into a planning document:

- **File count** — touching N files is not a planning signal; the dependency shape between those files is.
- **Repository size** — the size of the codebase does not scale the work.
- **Max subs** — the configured maximum number of subagents is a ceiling on parallelism, not a reason to add more.
- **Available agent count** — how many agents happen to be reachable is not a workload signal.
- **Security word alone** — a request mentioning security or privacy is not, by itself, a multi-subsystem undertaking. A bounded change that happens to touch auth is still a bounded change.
- **Refactor word alone** — the word "refactor" appearing in a request is not a planning trigger. Many refactors are bounded, with known checks and no dependency between files.
- **Research word alone** — "research", "investigate", or "explore" does not automatically justify a plan; the rules for investigation work are short and reversible.
- **One failed implementation** — a previous attempt that failed is not a planning signal. The failure fingerprint and the unchanged inputs are what matter.
- **Benchmark label** — a label like "spike" or "POC" attached to a request does not change the routing; the actual scope does.

This rule is the complement of the Scope Check above, not a replacement. Scope Check says **DO split a plan** when a spec covers multiple independent subsystems. This section says **DO NOT escalate to a plan** when the inputs only look big. Use both: the dependency shape and the route facts decide; the labels and counts do not.

A signal from this list combined with a real dependency (for example, a large file count plus a proven integration owner) is no longer excluded by this rule. The rule is about each input **alone**.

## Writing the plan

Write for an engineer new to this project. Include the files, changes and
checks each task needs. Return the plan in chat unless a file is requested or
required. Follow the user's instructions and repository conventions for path
and format; only in their absence default to `docs/plans/YYYY-MM-DD-<feature-name>.md`.
For an authorized independent review, a reviewer can use
[the plan review prompt](prompts/plan-document-reviewer.md).

## File Structure

Before defining tasks, map out which files will be created or modified and what each one is responsible for. This is where decomposition decisions get locked in.

- Design units with clear boundaries and well-defined interfaces. Each file should have one clear responsibility.
- You reason best about code you can hold in context at once, and your edits are more reliable when files are focused. Prefer smaller, focused files over large ones that do too much.
- Files that change together should live together. Split by responsibility, not by technical layer.
- In existing codebases, follow established patterns. If the codebase uses large files, don't unilaterally restructure - but if a file you're modifying has grown unwieldy, including a split in the plan is reasonable.

This structure informs the task decomposition. Each task should produce self-contained changes that make sense independently.

## Bite-Sized Task Granularity

**Each step is one action (2-5 minutes):**
- "Write the failing test" - step
- "Run it to make sure it fails" - step
- "Implement the minimal code to make the test pass" - step
- "Run the tests and make sure they pass" - step
- "Commit" - step only when authorized

## Plan Document Header

Use this header unless the user or project provides a template:

```markdown
# [Feature Name] Implementation Plan

> **For implementers:** Once execution is authorized, work through the tasks in order. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** [One sentence describing what this builds]

**Architecture:** [2-3 sentences about approach]

**Tech Stack:** [Key technologies/libraries]

---
```

## Task Structure

````markdown
### Task N: [Component Name]

**Files:**
- Create: `exact/path/to/file.py`
- Modify: `exact/path/to/existing.py:123-145`
- Test: `tests/exact/path/to/test.py`

- [ ] **Step 1: Write the failing test**

```python
def test_specific_behavior():
    result = function(input)
    assert result == expected
```

- [ ] **Step 2: Run test to verify it fails**

Run: `pytest tests/path/test.py::test_name -v`
Expected: FAIL with "function not defined"

- [ ] **Step 3: Write minimal implementation**

```python
def function(input):
    return expected
```

- [ ] **Step 4: Run test to verify it passes**

Run: `pytest tests/path/test.py::test_name -v`
Expected: PASS

- [ ] **Step 5: Commit (only if authorized)**

```bash
git add tests/path/test.py src/path/file.py
git commit -m "feat: add specific feature"
```
````

## No Placeholders

Every step must contain the actual content an engineer needs. These are **plan failures** — never write them:
- "TBD", "TODO", "implement later", "fill in details"
- "Add appropriate error handling" / "add validation" / "handle edge cases"
- "Write tests for the above" (without actual test code)
- "Similar to Task N" (repeat the code — the engineer may be reading tasks out of order)
- Steps that describe what to do without showing how (code blocks required for code steps)
- References to types, functions, or methods not defined in any task

## Name the Missing Measurement

A plan resting on a quantity nobody has measured has two honest options: measure
it, or name it as missing. Guessing a value and writing it down as if it were
derived is the failure, because the guess loses its provenance the moment it is
written and every later step inherits it as fact.

Write "mean service time under this workload is unmeasured; measure before
sizing" rather than a plausible number. That sentence is actionable. A fabricated
constant is not, and it cannot be distinguished later from one that was measured.

Watch for a specific error when sizing anything: **a resource budget gives a
ceiling, not a floor.** A connection limit, a memory cap, or a quota tells you how
many workers the system can admit — never how many the workload needs. The floor
is a demand-side question, and answering it requires arrival rate and service
time. Deriving a floor from a ceiling produces a number with the right units and
no meaning.

The same applies to a per-process resource multiplied by replica count. The
product is what the shared resource must supply, and it is easy to write a
per-process limit that is correct in isolation and exceeds the shared ceiling at
peak replicas. Check the product, not the factor.

## Remember
- Exact file paths always
- Complete code in every step — if a step changes code, show the code
- Exact commands with expected output
- DRY, YAGNI, TDD

## Self-Review

After writing the complete plan, look at the spec with fresh eyes and check the plan against it. This is a checklist you run yourself — not a subagent dispatch.

**1. Spec coverage:** Skim each section/requirement in the spec. Can you point to a task that implements it? List any gaps.

**2. Placeholder scan:** Search your plan for red flags — any of the patterns from the "No Placeholders" section above. Fix them.

**3. Type consistency:** Do the types, method signatures, and property names you used in later tasks match what you defined in earlier tasks? A function called `clearLayers()` in Task 3 but `clearFullLayers()` in Task 7 is a bug.

**4. Quality dimensions:** state what the plan's decisions move with the `weighing-quality-dimensions` skill if available, which owns the dimension sweep; otherwise list each quality a decision makes worse, by how much, and the test that would fail if it regressed further.

If you find issues, fix them inline. No need to re-review — just fix and move on. If you find a spec requirement with no task, add the task.

## Execution Handoff

Deliver the plan or give its actual saved path. If only planning was requested,
stop. Approval of a plan doesn't authorize execution, delegation or commits.

When execution is requested, honor the chosen mode. Offer only available options.

- **Isolation needed:** At execution time, use `using-git-worktrees` if available
  or follow the repository's isolation procedure.
- **Authorized delegation:** Use `subagent-driven-development` if available or
  assign one task per worker and review each result before integrating it.
- **Inline execution:** Use `executing-plans` if available or work through the
  checklist in order, verifying each task before the next.
