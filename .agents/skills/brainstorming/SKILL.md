---
name: brainstorming
description: Use when shaping an idea with its owner or when a feature, component or behavior change still has open design choices. Not for a fully specified, already approved change.
uses:
  - name: challenging-assumptions
    source: audacioustux/agents
  - name: mapping-complex-decisions
    source: audacioustux/agents
  - name: writing-plans
    source: audacioustux/agents
  - name: modelling-domains-and-events
    source: audacioustux/agents
---

# Brainstorming Ideas Into Designs

Check the request against the project's instructions, existing behavior, tests
and relevant history. What choice, if any, could still change the result?

## Choose the right conversation

| Situation | Next step |
| --- | --- |
| The whole small change is clear, approved and requested for implementation | Proceed within that scope, including the relevant checks. Don't manufacture questions, alternatives, a spec, a plan or another approval round. |
| A second opinion on one premise | Use `challenging-assumptions` if available; otherwise assess the premise directly. Advice alone authorizes no changes. |
| Interdependent decisions will remain open across sessions | Use `mapping-complex-decisions` if available; otherwise list the questions, dependencies and who can settle them in chat. |
| A design choice is still open | Work it out with the owner before implementing it. |

Small is not the same as settled. “Use the existing local date formatter on
this report only” can specify the whole change. “Fix report dates” doesn't say
whether to change the display or the time zone used to group records.

## Work out the design

1. Identify the goal, constraints, exclusions and observable success criteria.
   For independent subsystems, separate the decisions and agree which to tackle
   first. Don't ask the user for facts the project already supplies.
2. Ask one consequential question at a time. Explain what turns on the answer.
   Compare viable alternatives when there is a real trade-off; lead with your
   recommendation and why. If visuals would help and a browser is available, offer the
   [visual companion](references/visual-companion.md) separately and wait for
   consent. Otherwise stay in text.
3. Follow existing patterns. Describe each unit's responsibility, interface
   and dependencies. For several business concerns, use
   `modelling-domains-and-events` if available; otherwise name the concepts,
   who owns each piece of data and how the owners interact.
4. Present the proposed behavior and how to verify it. A short change may
   take a few sentences. For larger designs, explain the boundaries, data flow,
   failure cases and tests; check risky decisions before building on them.
   Get approval for the design before implementation, not a vote on each paragraph.

## Record only what's needed

Keep the design in the conversation unless the user or project calls for a
written spec. Follow their path and format, including existing repository
conventions. Only if none is given, use `docs/designs/YYYY-MM-DD-<topic>-design.md`.
Don't commit without authorization.

Check for missing requirements, contradictions, ambiguity and excess scope.
Resolve substantive gaps with the owner rather than silently picking an answer.
For an authorized independent review of a written spec, give the
[reviewer](prompts/spec-document-reviewer.md) its actual path. Present the spec
for any required review and renew approval if the design changes.

Stop at the requested deliverable. Design approval alone isn't permission to
build. For approved work needing a multi-step implementation plan, use
`writing-plans` if available; otherwise sequence the changes with a check for each.
