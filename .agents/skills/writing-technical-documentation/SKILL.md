---
name: writing-technical-documentation
description: Use when writing or restructuring a README, architecture overview, setup guide, runbook or technical reference for people using or operating a system. Not for sentence-level edits, auditing a design or fixing diagram syntax alone.
uses:
  - name: diagramming-with-mermaid
    source: audacioustux/agents
---

# Writing technical documentation

Start with the question the reader came to answer. A new contributor needs a
first working result. An operator mid-incident needs to know whether it’s safe
to act. If both land on the same README, give each a direct route rather than
making either read the other’s instructions.

## Choose one form per question

| Reader’s question | Lead with |
| --- | --- |
| Where does my request go? | A small inline Mermaid diagram of the running system or branching flow. Keep one level of detail per view. Separate proposals from deployed paths. |
| Which option fits? | A table with comparable values, units and constraints. Explain the deciding tradeoff in a sentence. |
| How do I do it? | Numbered steps from the required starting state to a result the reader can check. For a first lesson, show one safe working path. |
| What does this setting mean? | A lookup entry beside the name, including applicable version, default and exceptions where known. |
| Why this design? | Short prose about the constraint, choice and consequence. |

Use the project’s conventions. If one sentence is clearer or the destination
can’t render diagrams, use text. For Mermaid, use `diagramming-with-mermaid`
if available; otherwise check the arrows against the implementation and preview
the result. Don’t repeat the diagram as a paragraph.

## Make the next action safe

Put the target, permissions, stop condition and any irreversible consequence
**before the affected command**, not in a footer. Distinguish tested paths from
untried variants where they diverge. Give the recovery action when known.
Never run a live change just to verify the instructions.

For example, instead of “Restore the backup; see caveats below”:

> **Staging only.** Stop if another writer is active or its status is unknown.
> Restore to a new volume and compare the sample records with the manifest.
> Production recovery hasn’t been rehearsed.

## Check the reading path

| Symptom | Correction |
| --- | --- |
| A long trace separates the warning from the action | Link or collapse the trace, keeping the decision and warning visible. |
| Two pages list the same changing defaults | Keep one authoritative reference and link to it from the task. |
| A step depends on something said only in chat | Read from the entry link without the conversation. Supply the missing prerequisite or link. |

Check links and safe examples against the target version. For a consequential
handoff, ask a fresh reader to identify the next action, when to stop and what
would prove success from the page alone. If working solo, walk that path yourself.
