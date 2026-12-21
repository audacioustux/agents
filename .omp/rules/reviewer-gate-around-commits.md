---
name: reviewer-gate-around-commits
description: Review the change being delivered, including native selective commits.
alwaysApply: true
---

Before committing, inspect the selected diff, including every deletion. Use the
native commit draft or the staged diff, whichever will actually be committed.

Follow stricter project rules first. For routine, reversible edits, run the
relevant checks. Don't request another review just because a commit was made.

For a feature, a substantial refactor or a change to shared configuration or
policy, get a fresh independent review of the complete change before publishing
or merging. For credentials, authorization, money, inventory, migrations or
production changes, also challenge the design independently before implementing.

Give the reviewer the requirements, exact base and tip (or frozen patch) and
check results. Resolve blocking findings before proceeding. Recheck changed
behavior and review material corrections, not unchanged work. An advisor note,
green CI or an unavailable reviewer does not satisfy a required review.
