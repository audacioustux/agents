---
name: testing-skills
description: Use when a skill is written or edited, before relying on it, or when its triggers, evaluation criteria or results are in doubt.
uses:
  - name: verifying-before-completion
    source: audacioustux/agents
  - name: test-driven-development
    source: audacioustux/agents
  - name: writing-skills
    source: audacioustux/agents
---

# Testing Skills

A skill that has never been tested is a hypothesis. Skills that enforce discipline are the ones agents rationalize their way around, so the test is adversarial: give an agent a reason to skip the skill and see whether it does.

## The Iron Law (Same as TDD)

```
NO SKILL WITHOUT A FAILING TEST FIRST
```

This applies to NEW skills AND EDITS to existing skills.

If a draft already exists, set it aside. Preserve other people's work. Reproduce the problem with a clean baseline before using the draft, even for a one-line change. A passing draft with no observed baseline failure does not show an improvement.

**Background:** the `test-driven-development` skill explains why this matters, if installed. Same principles apply to documentation.

## Testing All Skill Types

Choose a [test for the skill type](references/testing-skill-types.md). A reference needs a lookup and a task using the answer, not a manufactured incentive to disobey.

## Common Rationalizations for Skipping Testing

| Excuse | Reality |
|--------|---------|
| "Skill is obviously clear" | Clear to you ≠ clear to other agents. Test it. |
| "It's just a reference" | References can have gaps, unclear sections. Test retrieval. |
| "Testing is overkill" | A short counterexample can show whether the rule changes a decision. |
| "I'll test if problems emerge" | A missed trigger or wrong application can go unnoticed. Try both a realistic paraphrase and an application case. |
| "Too tedious to test" | Start with the cheapest case that can expose the failure. |
| "I'm confident it's good" | Confidence isn't evidence. Test anyway. |
| "Academic review is enough" | Reading ≠ using. Test application scenarios. |
| "No time to test" | Keep the revision marked unverified until the missing trials run. |

## Bulletproofing Skills Against Rationalization

If the agent knew the rule but chose to bypass it, see [closing loopholes](references/bulletproofing.md). A faulty grader needs a different fix.

## RED-GREEN-REFACTOR for Skills

Follow the TDD cycle:

### RED: Write Failing Test (Baseline)

Choose the comparison before looking at the candidate's output. For a new skill, omit it but keep its neighbours installed. For an edit, use the shipped version including its references. For a merger, use the original combination. Removing an existing skill only tests whether *having* it helps, not whether the edit is better.

Name the failure and the observation that would reverse the decision. Reserve at least one unseen case outside the examples used to write the fix.

**If results can vary**, plan matched repeats for both versions before starting. Justify any run count or pass threshold from the task's risk, observed variation or budget. If none is known, give the comparison procedure, not invented numbers.

Run the baseline with a fresh agent and record:
- What choices did they make?
- What rationalizations did they use (verbatim)?
- Which pressures triggered violations?

**Test the grader before trusting a failure or a pass.** Run the check on a plausible wrong artifact and a valid variation. For a report listing the two failing jobs `build` and `lint` in any order, reject `["build", "build"]` and accept `["lint", "build"]`. A length check misses the duplicate; a literal string comparison can reject the right answer. If either control is misgraded, repair the check and rescore both versions before changing the skill.

### GREEN: Write Minimal Skill

Write skill that addresses those specific rationalizations. Don't add extra content for hypothetical cases.

Keep the model, task, tools, inputs and budget fixed. Start each run in a fresh context with the same starting files and a separate output location. Test two questions separately:

- **Discovery:** present the actual catalog and realistic requests without naming the answer. Include a paraphrase that should trigger, a near miss a sibling owns and a request needing neither. Record both missed and stolen work.
- **Execution:** supply the intended skill directly. Check mechanical requirements with code where possible. Cite the output or action trace that settles each verdict; a claim without evidence cannot pass. For subjective choices, hide which version produced which artifact and reverse the order before judging a close call.

Save the prompt, fixture revision, outputs and passes/attempts per case for both versions. Use synthetic or de-identified cases in a shared corpus. Keep sensitive originals only where retention is authorized; never publish raw session traces. Don't retry until green. Regrade the same saved artifact to separate grader disagreement from changes in agent behavior. If the difference could be noise, report it as inconclusive.

For a recurring release check, keep a fixed panel separate from the unseen cases. Record the actual model, runner settings, grader, catalog revision and per-case selections. A changed prompt or answer key is a new comparison even under the old ID. Verify the expected cases ran exactly once per planned trial: a missing result is incomplete, not a pass. Compare losses by case, not just totals. If the model also changed, replay the old catalog on the new model before attributing a change to the skill; without a matched comparison, leave the cause open.

Reject an edit that fixes the rehearsed prompt but loses a previously correct case, steals a sibling's work or fails the held-out case. If the only difference is wording, report a tie. A correct-sounding answer about a test isn't evidence that the artifact passed it.

### REFACTOR: Close Loopholes

Fix a demonstrated gap, then retest. Once a held-out case guides a rewrite, it is a regression case; reserve a new one for the next comparison.

For discipline skills, use the [pressure-test checklist](references/testing-with-subagents.md#testing-checklist-tdd-for-skills).

## Before release

Check each skill separately, then test discovery across the combined catalog.
If no fresh session or independent reader is available, record which trials
couldn't run. A self-check is not a passing comparison. Keep that revision
unverified until the missing trials run. Follow the project's approval and
installation rules; a successful evaluation isn't permission to publish.

## Writing the skill itself

Structure, naming, description, and file layout are the `writing-skills` skill. This one starts once a draft exists.

A skill that passes its pressure test is not yet proven in use. Before claiming it works, the `verifying-before-completion` skill applies here too, if installed.

## Deeper references

| Read | When |
|---|---|
| [Pressure scenarios](references/testing-with-subagents.md) | Choosing a pressure and running the test with a subagent |
| [Persuasion principles](references/persuasion-principles.md) | Understanding why a particular pressure might matter |
| [Example campaign](examples/claude-md-test-campaign.md) | Comparing instruction variants for skill discovery |
