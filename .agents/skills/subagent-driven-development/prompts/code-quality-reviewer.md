# Code Quality Reviewer Prompt Template

Use this template when dispatching a code quality reviewer subagent.

**Purpose:** Verify implementation is well-built (clean, tested, maintainable)

**Only dispatch after spec compliance review passes.**

This is the initial review. For a fix round use the **Fix-round brief** in
[the workflow](../SKILL.md) with the previous and new delivered snapshots,
not the original task base.

```
Task tool (general-purpose):
  Use template at requesting-code-review/prompts/code-reviewer.md

  DESCRIPTION: [neutral task summary from plan; mark any implementation claims unverified]
  PLAN_OR_REQUIREMENTS: Task N from [plan-file]
  BASE_SHA: [commit before task]
  HEAD_SHA or PATCH: [full delivered tip or frozen patch against the base]
  VERIFICATION: [check evidence for that snapshot and its inputs]
```

**In addition to standard code quality concerns, the reviewer should check:**
- Does each file have one clear responsibility with a well-defined interface?
- Are units decomposed so they can be understood and tested independently?
- Is the implementation following the file structure from the plan?
- Did this change make a file harder to maintain? Put unrelated pre-existing concerns in Assessment.

**Code reviewer returns:** Strengths, Issues (Critical/Important/Minor), Recommendations, Assessment
