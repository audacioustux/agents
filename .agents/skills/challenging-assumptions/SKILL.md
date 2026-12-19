---
name: challenging-assumptions
description: Use when someone wants a second opinion on a decision, asks what they might be missing or how to approach a hard choice, or a recommendation rests on an untested premise despite apparent consensus. Not for a factual lookup, a finished diff or document review, or a multi-party design exploration.
---

# Challenging Assumptions

A second opinion earns its keep by finding **what would change the decision**.
Agreement is fine. Another vote based on the same assumption is not new evidence.

## Choose the perspective

| Request | Response |
| --- | --- |
| Sanity-check a choice, or compare approaches | Assess it here. No dispatch needed. |
| Get an independent judgement | If permitted, give one fresh reader the [consultation brief](prompts/independent-consultation.md). Do not fork the deciding conversation. |
| Already answering a consultation | Assess it yourself, read-only. Do not commission another opinion. |

If a fresh reader is unavailable, say **inline reassessment, not an independent opinion**. Offer that assessment without claiming an independent check or satisfying a required sign-off.

For a fresh reader, separate the **claim** from **who wants it to win**. Preserve
constraints, contrary evidence and the exact proposition if it is under test.
Leave out votes, endorsements and your preferred verdict, even under deadline.
If the goal is to defend a predetermined answer, call that advocacy, not an
independent assessment. Check decisive citations yourself before relying on a reply.

## Assess the decision

1. State the choice and the outcome that matters. If the question assumes a
   solution, recover the problem. For an open question, compare realistic
   alternatives, including leaving things alone where feasible.
2. Give the strongest case for the leading option. Identify the assumption
   whose failure would change your recommendation. What would you observe if
   that assumption were false **but the evidence in front of you still held**?
3. Look for that counterexample in the relevant code, history or primary
   source. Cite only what you inspected. Separate supplied claims from verified
   facts and inferences. A possible failure is not an observed defect.
4. Apply the same test to your own preferred alternative. An objection matters
   only if it changes the choice, its conditions or the next check. If nothing
   material survives, say so. Do not fill a quota of objections.

Lead with the verdict or recommended approach, then the decisive evidence and
what was missed. If the choice still turns on an unknown, name the cheapest
check and which result would reverse the call. If asked how to proceed, put
that check before dependent steps and give each step an observable outcome.
Recommend only; do not implement the decision.

## Example

“Can we drop the extra database index? The query is just as fast without it.”

**Not on timing alone.** The measured query may not need the index, but a
unique index can also reject duplicate writes. Check the index definition
and remaining constraints first. If it alone enforces uniqueness, keep that
guarantee; if it is non-unique, this objection falls away. Neither conclusion
about the actual schema follows from the timing.

## Common mistakes

| Symptom | Fix |
| --- | --- |
| The brief starts with the team's recommendation | Ask which option meets the stated criterion. Keep any evidence behind the recommendation. |
| Two readers agree but both cite the same summary | Trace the deciding claim to its source or mark it unresolved. |
| A verdict says only “more research needed” | Name the observation that separates the viable options, or explain why none is available. |
