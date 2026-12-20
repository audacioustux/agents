# Which work can resume?

Design review, 2026-12-20 UTC. Start with ordinary OMP for a single change. Use local subagents for work that needs the current conversation. For independent changes to one revision, the [delivery experiment](https://github.com/audacioustux/agents/pull/104) adds an inspectable combined candidate. **It is a draft, not part of this main-branch baseline.** The [benchmark record](benchmarks.md) does not establish unattended operation.

## What the supervised experiment buys

At [d289f6e](https://github.com/audacioustux/agents/tree/d289f6ea8ee96570cc7a76751c6dbd15df7d4dbd/delivery), one Bun process runs isolated OMP SDK workers against a clean, fixed Linux checkout. Use the [operator instructions](https://github.com/audacioustux/agents/blob/d289f6ea8ee96570cc7a76751c6dbd15df7d4dbd/delivery/README.md) at that revision. The invocation takes a manifest on stdin or from a file; keep the exact input privately. No additional coordinator model is needed for dispatch.

- A worker holds its slot through capture and cleanup. Starting workers need room even before their usage appears in OS counters. The first model response is a heuristic for when to stop reserving startup headroom, not proof of peak usage. Neither admission nor the per-invocation cost gate enforces a hard resource budget.
- Direct role selectors allow checking the reported route and effort. The gateway owns account routing; no local account rotation. Only an evidenced pre-work quota rejection qualifies for the scheduler's bounded retry. A partial response is not a clean rejection.
- A reviewer in the writers' batch sees **the original base**. Inspect the patches, build the candidate, then give a fresh reviewer its full diff and revision. Run the actual project gates on that exact commit and tree. A new check invalidates the old receipt. The environment label is supplied by the operator, not independently attested.
- One correction round is operator policy, not CLI enforcement. Reject the faulty candidate, replace only faulty assignments under new names, rebuild, review and check again. Stop on another defect. Acceptance advances a private ref, not the target branch. Landing requires separate permission and confirmation at the destination.

[Relay](../../relay/README.md) still offers a sandboxed unattended queue. A separate working directory and restricted model tools are not equivalent to a sandbox. Keep untrusted code out of the supervised runner, including its verification commands. Do not copy the [historical dispatcher](../plans/relay-dispatch-cost.md) merely to reproduce its queue interface.

## Where to run an assignment

Keep ordinary agents, incremental builds, language servers and tests together on one trusted host. Compare against offload using verified results/hour, cold and warm caches, queue time and replay cost. Delegate a whole independent change to a second host when useful; exchange commits rather than synchronize mutable workspaces. Neither local execution nor an agent's own test report bypasses independent review or required repository checks. See the [companion host design](https://github.com/audacioustux/tux.bd/pull/3).

## H: test the failure boundary first

[Local PTY trials](recovery-trials.md) recovered interrupted read-only sessions but also demonstrated a repeated effect. **Documented, not demonstrated after host loss:** installed OMP help `omp://session-operations-export-share-fork-resume.md`, section “CLI --restore”, distinguishes reopening a transcript (`--resume`) from continuing an interrupted interactive turn (`--restore`). Eligible non-isolated persisted children may revive first. An entirely interrupted tool batch may run again. A process, shell, in-memory evaluation or open connection does not come back with its transcript.

For **managed delivery**, never use `--restore` or `/restart` to replay the operator. Inspect `delivery status`, private refs, the Git common directory's SQLite database, retained workspaces, session files and completion seals together. Preserve paths and identities across recovery. Inspect remote jobs before retry. Reuse an identical manifest only after reconciliation; a missing seal, changed digest, ambiguous claim or orphan ref requires inspection, not expiry. A second clone has no knowledge of the first clone's claims.

The operator should run these experiments on disposable fixtures before enabling any automatic restart. Record the OMP build, model, base, session and job identities, failure point, durable artifacts, actual tool calls, elapsed time to useful work and reviewer verdict. Run each with a control that completes normally. Test simultaneous sessions, not just the newest one.

| Cut or fault | Evidence required to proceed |
|---|---|
| Drop SSH, then kill the OMP process separately during read-only research | Disconnect leaves the same process working. Restore maps each eligible turn and nested child to its own objective once; completed, cancelled and intentionally exited work stays stopped. |
| Kill during edit, during patch write and after seal before database commit | Compare file bytes and claim history. No silent loss reported as success; only matching complete artifacts recover. Preserve damaged or ambiguous attempts for inspection. |
| Lose remote verification before its final marker, or change the candidate after checking | No valid passing receipt. Reconcile the executor before any repeat. |
| Simulate an external write succeeding before its acknowledgement is recorded | Use a disposable destination with an independent operation log. Reconcile by stable operation ID; zero duplicate effects. If outcomes cannot be queried, block for an operator. |
| Lose gateway access, then restore it | No silent route substitution, partial assignment replay or unbounded retry. Record rejected attempts and any duplicate model spend. |

A successful process kill test does not demonstrate recovery from disk loss. Test replacement separately. If unrestricted tools can replay a mutation, only reopen the conversation for inspection. Do not rely on a prompt to enforce a permission boundary.

## I: when a queue would earn its cost

**Proposal only.** Compare an ordinary local batch, Relay, a repository workflow and a durable assignment on the same independent task. Require prior approval and a capped test budget before provisioning anything. Compare submission through verified result including correction; no unresolved regression counts as a pass. Keep local work local. Prefer GitHub Actions for repository events, schedules, logs and permissions. Try a queue only if work must outlive the submitting host and another authorized host must be able to finish it. A terminal inventory solves observation, not this problem.

A minimal experiment would use [SQS Standard](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues-at-least-once-delivery.html) for delivery and [conditional object writes](https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html) for coordination. No worker may publish to a protected target. No secrets in messages. Keep briefs, patches and logs private, scoped per project with a cleanup deadline. Validate the submitting principal, allowed repository, immutable base, brief digest, verification requirements and worker capabilities before execution. Treat content as untrusted data. A Mac worker needs its own validated execution path: the Linux scheduler assumes cgroup v2 and flock.

A conditional write arbitrates concurrent updates; it does not authorize them. Only a trusted coordinator may change ownership and completion records. Workers can submit results for their own attempts, never fetch a new version and grant themselves authority. The coordinator must authenticate the attempt and reject stale generations even when a caller knows the current version. If that requires an additional privileged service, count it against the queue before choosing this design.

The trusted coordinator owns queue receipts and all transitions below; it dispatches only isolated work to executors. Set a maximum replay horizon covering queue retention, quarantine, manual redrive and backup recovery. Keep authoritative records beyond it; reject expired IDs even after cleanup.
1. Bind a logical ID to immutable inputs in one authoritative record. Acquire local capacity before receiving. Claim by conditional update with a fresh attempt ID and generation. Extend [visibility](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html) while working; this reduces duplicate compute but does **not** prove ownership.
2. Write immutable attempt-specific artifacts. Require the candidate and evidence to be retrievable and digest-checked independently of the worker's disk. Redelivery alone restores no edits or reasoning. Allow takeover only through a conditional transition on the same record; if liveness is ambiguous, stop for reconciliation.
3. Only the coordinator commits a result pointer, conditionally against the still-current claim version. It rejects reports from superseded attempts. Never delete or recreate the authority record during the replay window. Acknowledge only after durable completion; redelivery of a completed ID verifies the same result and acknowledges without dispatch. Quarantine repeated failures for inspection.

For any later protected publication, a separate trusted verifier must reproduce the checks on the exact candidate. Serialize by destination and bind a stable publication ID to that revision and expected prior target. After a lost reply or snapshot rollback, consult the destination's history, not just restored local records. If success cannot be distinguished from failure, stop rather than repeat.

Race two consumers, partition one across takeover, kill after upload and after completion before acknowledgement, and redeliver a changed brief under an old ID. Require one immutable winning result, no stale overwrite, no false verification and no duplicate publication. Count wasted requests and time blocked. A result pointer cannot make a deployment exactly once. Keep external mutations outside this protocol. If the storage policy cannot enforce these transitions, reject the prototype; consider a transactional store only for a demonstrated gap. If Actions meets the same requirements with less maintenance, stop there.
