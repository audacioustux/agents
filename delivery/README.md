# Managed OMP delivery

Run a batch of independent writers in OMP, inspect the resulting patches, and check a combined Git revision without applying it to your checkout. For trusted projects only. This is an **opt-in, operator-led workflow**, not a sandbox, an unattended queue or a replacement for approval on a protected branch.

Requires Git, Bun and OMP (tested with Bun 1.4.4 and OMP 19.8.4). No installation or global configuration changes. Run from a dedicated clean checkout with a configured Git author. Don't run from a Git hook or with alternate Git environment bindings. Keep local credentials and unrelated material out of worker workspaces. The database contains task text and check arguments; never pass secrets in either.

## Bounded runs on Linux

Use `run` for independent jobs on one fixed revision. It needs Linux cgroup v2, `flock`, GNU `timeout` and a dedicated clone. Set OMP's global `task` (writer), `smol` (scout and coordinator) and `slow` (reviewer) roles to direct `provider/model:effort` selectors. Use a different review model from the writer. Never use gateway aliases for these roles: OMP can check the route it was served, not the gateway's internal implementation.

Save a JSON array **outside the checkout**, for example:

```json
[
  {"name":"Cart", "kind":"write", "task":"Reject negative quantities in src/cart.ts and add a regression test."},
  {"name":"Storage", "kind":"research", "task":"Which module owns cart persistence? Cite the file and function."},
  {"name":"Audit", "kind":"review", "task":"Review the current checkout's quantity validation. Give a counterexample or explain why it holds."}
]
```

```sh
delivery() { bun /path/to/agents/delivery/cli.ts "$@"; }
delivery run /path/to/jobs.json 16
delivery status
```

Use unique alphanumeric names beginning with a letter (32 characters maximum). Every worker sees the **starting revision**, not other workers' patches. To review a change, supply the diff in a separate review brief or run against that candidate in a clean clone. A report is not an approval. Review writers' patches before `build` as below.

`run` takes a per-user lock, probes Git's untracked cache in dedicated clones and admits up to 16 jobs at a time subject to memory, CPU/load and disk headroom. It launches one non-interactive OMP session per wave (30-minute timeout), with optional Git locks off, no project context files, rules or skills, and exact per-call models. OMP tears down its workspaces on exit. Sessions and patches remain under `~/.local/state/omp-delivery/`; keep them private and retain them through integration. A remaining workspace stops the run, not a reason to delete it. No sandbox, account rotation, automatic build, deployment or background daemon is provided.

On pressure or interruption, inspect `delivery status` and rerun the same manifest. A `reserved` job without a committed dispatch can be requeued under the lock. A `claimed` job is never sent again: completed output is reconciled from its child transcript and patch, and ambiguous attempts require inspection. A writer needs a digest before `build`; `reported` answers appear in `scheduled`. Preserve any residual workspace outside its wave before retrying. Abandon only confirmed inactive, unusable attempts, then remove those entries and give corrections fresh names. A different brief, route or base cannot reuse a name. Submit a separate manifest of independent planned jobs if one attempt needs investigation.

## One batch

```sh
# Point this at the script in the agents checkout.
delivery() { bun /path/to/agents/delivery/cli.ts "$@"; }
delivery plan Cart
delivery plan Search
delivery start
```

Inside that session, give OMP the precise changes and tell it to dispatch **one native `task` batch**, `tasks` named exactly `Cart` and `Search`, each `isolated: true`, with plain task text. No custom tools. Use names beginning with a letter and containing up to 64 letters, digits, hyphens or underscores. Identifiers are single-use across all linked worktrees. A retry is a new name. Keep the source branch stationary throughout the batch. OMP executes agents; the operator controls when to build, test and accept.

The interactive launcher allows eight concurrent tasks, captures patches without applying them and disables automatic subagent diagnostics. It does not share the scheduler's lock or headroom checks. Do not mix it with a scheduled run. It disables extension discovery. Do not override these settings in-session. The extension restricts model tool calls to read-oriented coordination, tasks and isolated worker edits; it cannot prevent arbitrary commands outside that surface. **If extension loading reports an error, stop.** Don't use other dispatch paths or reuse a session started outside this workflow.

In another terminal, from the same checkout:

```sh
delivery status
# Inspect transcripts and patches before building. No push or branch checkout.
rev=$(delivery build Review1 Cart Search)
git diff HEAD "$rev"
# Use the project's actual acceptance command and a concrete environment id.
delivery check Review1 local linux-bun-1.4.4 -- bun test cart.test.ts search.test.ts
# After review, paste the receipt digest from that successful check.
delivery accept Review1 "$rev" "$receipt"
```

`check` runs in a fresh detached worktree, not the development directory. Ignored dependencies aren't installed for you. Use a trusted project command that sets up what it needs. Check output goes to stderr, the result to stdout. Use a single command covering all required gates: starting another check invalidates the previous receipt, even if the new one is interrupted. The receipt binds the exact candidate, tree, mode, arguments, operator-supplied environment identifier and exit status. It isn't a signature or a substitute for reading the result. A dirty verification checkout is retained for inspection.

`remote` instead of `local` requires an existing compatible `remote --commit --tracked-only` executor. It must export the full source revision in `REMOTE_HEAD`, expose the matching tree and relay the command's stdout. A zero exit without the matching end marker isn't a pass. No local fallback. Confirm that sending the project to that executor is authorized. Check remote job state before retrying after a lost connection.

`accept` advances **only** `refs/omp-delivery/accepted` by compare-and-swap. It never merges, pushes or advances HEAD. Use the repository's review and landing procedure separately. For another train start from the accepted revision in a clean checkout. For a prerequisite use `delivery plan Next Cart` there: dispatch requires the accepted Cart candidate in HEAD's ancestry. Don't treat a squash as proof of ancestry. Independent clones do not share claims.

## Speculation and rejection

To test A+B and A+B+C concurrently, build `First` from A and B, then `delivery build Second --after First C` **in the original checkout**. This applies C to the exact first candidate without rerunning A and B. Verify each separately. Accept First before Second; accept Second from a clean linked checkout at First's revision. Never skip a failed predecessor.

If B breaks the group, `delivery reject Second "$second_sha"` then `delivery reject First "$first_sha"`. Rejection invalidates receipts and releases the unchanged artifacts to `claimed`. Keep the session files. `delivery build Revised A C` reuses both patches on the original base. Changed patch bytes require a new assignment. Rejected refs remain available for diagnosis; accepted trains cannot be rejected.

## Recovery

The Git common directory holds `omp-delivery.sqlite` and the private refs. Keep the session files until results have been promoted. Run `delivery status` before resuming; do not use `/restart` or `--restore` to replay work. `delivery start --resume /absolute/path/session.jsonl` reopens a managed conversation, not the old process. Reconcile externally running work first.

| State | Owner action |
|---|---|
| `planned` | Dispatch at the recorded clean HEAD or abandon the unused name. |
| `claimed` | Match parent session, tool call, item and assigned agent. For `/path/session.jsonl`, inspect `/path/session/AGENT.jsonl` and `AGENT.patch`. No binding, failed child, nested changes, missing or ambiguous patch: stop that item. Preserve interrupted files at the child header's `cwd`. Never infer success from a name or timestamp. |
| `candidate` | Inspect `refs/omp-delivery/candidates/TRAIN`. Review and verify; if rejected, keep the ref and issue a fresh correction rather than overwriting it. |
| `accepted` | Check the actual target branch before declaring it landed. |

Only after confirming an attempt is inactive and preserving its work, use `delivery abandon Cart 1` to retire a planned or claimed id. No automatic expiry or deletion. If Git was updated before the database committed, inspect any orphan candidate ref; do not overwrite it. Retry acceptance of the same verified revision to reconcile a successful ref advance. A moved target, conflicting receipts or any unlisted transition requires inspection, not a forced update.

Run `bun test delivery` from this repository to exercise the database transitions, temporary Git repositories and offline remote protocol fixtures. No live compute account required.
