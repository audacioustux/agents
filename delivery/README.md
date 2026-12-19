# Managed OMP delivery

Run a batch of independent writers in OMP, inspect the resulting patches, and check a combined Git revision without applying it to your checkout. For trusted projects only. This is an **opt-in, operator-led workflow**, not a sandbox, an unattended queue or a replacement for approval on a protected branch.

Requires Git and Bun. For `run`, install the pinned OMP SDK once with `cd /path/to/agents/delivery && bun install --ignore-scripts`. `start` uses the OMP CLI instead (tested with Bun 1.4.4 and OMP 19.8.4). No global configuration changes. Run from a dedicated clean checkout with a configured Git author. Don't run from a Git hook or with alternate Git environment bindings. Keep local credentials and unrelated material out of worker workspaces. The database contains task text and check arguments; never pass secrets in either.

## From a normal OMP session

For one change, use ordinary OMP. For several independent changes that need a shared check, link the installed script from the agents checkout (`ln -s "$PWD/delivery/cli.ts" ~/.local/bin/omp-delivery` with `~/.local/bin` on PATH). Invoke the repository skill in a fresh session:

```text
/skill:orchestrating-parallel-delivery Run the approved Cart and Search changes in a clean clone. Review and test the combined candidate. Stop before acceptance.
```

The operator agent supplies the assignments on stdin with `omp-delivery run -`. You don't need a second coordinator session or a jobs file. Keep the exact input for recovery. The skill requests an independent review of the actual base-to-candidate diff and allows one in-scope correction round before stopping. These are instructions for the operator, not CLI enforcement. The check receipt proves neither review nor permission to publish.

## Bounded runs on Linux

Use `run` for independent jobs on one fixed revision. It needs Linux cgroup v2, `flock` and a dedicated clone. Set OMP's global `task` (writer), `smol` (scout) and `slow` (reviewer) roles to direct `provider/model:effort` selectors. Use a different review model from the writer. Never use gateway aliases for these roles: OMP can check the route it was served, not the gateway's internal implementation.

Pipe a JSON array to `run -` or save it **outside the checkout**, for example:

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

`run` holds a per-user lock and enables Git's untracked cache locally in compatible dedicated clones unless already configured. One Bun process dispatches approved briefs directly to isolated OMP workers, without a coordinator model. Each worker has 30 minutes and gets read, glob and grep; only writers also get edit and write. No delegation, project instructions, MCP or build commands. This is not a sandbox.

The lower of the requested limit and OMP's nonzero global `task.maxConcurrency` counts workers through patch capture and teardown. After each completion, remaining RAM and disk limit **new and starting** workers; CPU and load limit total concurrency. The first model response marks a worker as past startup. These are estimates, not reservations. With no active workers, the scheduler waits up to two minutes for pressure to clear. A fatal failure stops admission and drains active workers. Keep sessions and patches under `~/.local/state/omp-delivery/` private and available through integration.

With OmniRoute, leave account selection and upstream limits at the gateway. `run` shares OMP's global `session.warnCost` and `session.maxCost` across workers and retries in **one invocation**. A new invocation starts at zero and is separate from the calling session. OMP uses reported or estimated costs; missing pricing and in-flight requests make this unsuitable as a hard billing limit. No dollar cap is set by this tool. If the task requires an enforced sandbox or a hard budget, don't use this runner.

After an interruption, inspect `delivery status` and rerun the same manifest. A captured writer has a digest; `reported` answers appear in `scheduled`. Completed jobs are not dispatched again. The scheduler checks model availability, effort and credentials before dispatch. A replay recovers completed artifacts whose saved digest still matches. Inspect any retained workspace before moving it aside. Without a saved digest, do not assume an apparently complete patch is intact or a missing transcript means nothing ran. Inspect that claim manually. Only abandon confirmed inactive, unusable attempts, then give corrections fresh names. A different brief, route or base cannot reuse a name.

A confirmed quota rejection before any tool or answer returns the job to `planned` with a new attempt number. The affected model pauses across effort levels in this checkout; other models can keep running. After OMP's bounded request retry, the scheduler allows one retry pass and waits at most a minute for a reset. For longer waits, check `rateLimits` in `status` and rerun after reset. It never substitutes models or replays partial work. A mid-task failure needs inspection; submit independent planned jobs separately if necessary.

## Alternative: restricted interactive coordinator

```sh
# Point this at the script in the agents checkout.
delivery() { bun /path/to/agents/delivery/cli.ts "$@"; }
delivery plan Cart
delivery plan Search
delivery start
```

Inside that session, give OMP the precise changes and tell it to dispatch **one native `task` batch**, `tasks` named exactly `Cart` and `Search`, each `isolated: true`, with plain task text. No custom tools. Use names beginning with a letter and containing up to 64 letters, digits, hyphens or underscores. Identifiers are single-use across all linked worktrees. A retry is a new name. Keep the source branch stationary throughout the batch. OMP executes agents; the operator controls when to build, test and accept.

The interactive launcher allows eight concurrent tasks, captures patches without applying them and disables automatic subagent diagnostics. It does not share the scheduler's lock or headroom checks. Do not mix it with a scheduled run. It disables extension discovery. Do not override these settings in-session. The extension restricts model tool calls to read-oriented coordination, tasks and isolated worker edits; it cannot prevent arbitrary commands outside that surface. **If extension loading reports an error, stop.** Don't use other dispatch paths or reuse a session started outside this workflow.

## Review and verification for either path

From the same checkout, after the writers finish:

```sh
delivery status
# Inspect transcripts and patches before building. No push or branch checkout.
rev=$(delivery build Review1 Cart Search)
git diff --no-ext-diff --no-textconv HEAD "$rev"
# Give the independent reviewer the full base and candidate IDs, not a summary.
# Read the candidate with git show "$rev:path/to/file", not from the source checkout.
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
