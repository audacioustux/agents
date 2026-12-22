# Recovering interrupted work

## Can I continue?

```mermaid
flowchart TB
    accTitle: Reconnect, inspect or stop after interruption
    accDescr: Reattach if the original process is still alive. Otherwise reopen the transcript for inspection. Check any possible writes at the destination before deciding whether work can continue.
    live{Still running?} -->|Yes| attach[Reattach to Zellij]
    live -->|No| resume[Inspect with --resume]
    resume --> effect{Possible write?}
    effect -->|No| read[Continue reading]
    effect -->|Yes| verify[Check destination]
    verify -->|Unknown| hold[Stop and reconcile]
    verify -->|Complete| keep[Keep result]
    verify -->|Proven absent| retry[Retry if authorized]
```

If ownership is unclear, stop. A closed terminal does not prove a worker stopped. Match the exact session, files and external operation before continuing. These trials didn’t test [n9’s boot command](https://github.com/audacioustux/tux.bd/blob/main/nodes/n9/host/workspace.nix) (`omp --session-id`) after an interrupted write.

## Managed delivery

**Experimental.** This section applies only if you installed `omp-delivery` from [PR #104](https://github.com/audacioustux/agents/pull/104). It isn’t part of standard OMP.

Never replay a managed operator with `--restore` or `/restart`. From the original clone, run `omp-delivery status` and compare the Git common directory’s SQLite claims and private refs with the saved sessions, workspaces and patch digests. A second clone has no record of the first clone’s claims.

| Interrupted at | Before continuing |
| --- | --- |
| Worker edit or patch capture | Preserve the workspace. Match the job, attempt and completion seal. Missing or conflicting evidence needs inspection, not expiry. |
| Candidate creation | Inspect orphan refs before rebuilding. Reuse an identical manifest only after reconciling its completed jobs. |
| Remote check | Verify the executor’s status. A missing completion marker or changed revision means there is no passing receipt. |
| External write | Query the destination by stable operation ID. A restored snapshot may predate a successful publication. Never infer failure from a missing reply. |

## Interactive trials

**Use `--resume` for inspection if a tool might have changed something.** In a disposable session, `--restore` passed an unknown outcome to the model. When the model requested the same append again, the destination recorded the operation twice. When it requested a read instead, the original entry was still there. Neither the conversation nor a successful final answer proves how many times a write happened.

For interrupted read-only work, `omp --restore /absolute/path/to/session.jsonl` continued two distinct sessions and a nested task tree on the same host. Select each known session deliberately. Wait for the child results before accepting a parent answer. These results concern ordinary interactive OMP, **not** permission to replay the [managed delivery operator](README.md).

<details>
<summary>Trial setup, timings and failure cases</summary>

### What ran

2026-12-20 UTC, Linux, installed OMP 19.8.6. A driver launched the real TUI in fresh 128 × 40 PTYs with temporary homes, agent directories, workspaces and session storage. A scripted OpenAI-compatible streaming endpoint on loopback (`lab/probe`) chose the calls and withheld responses at specific points. OMP ran its own `read`, `edit`, `bash`, `task` and `wait` tools. The fixtures used automatic approval, no extensions, no LSP, no composer predictions, non-isolated tasks and a recursion limit of two. No project checkout, paid model or external destination was involved.

The driver sent `SIGKILL` to the fixture process group, waited for process death, then launched a new interactive process against the explicit JSONL path without a prompt. It compared terminal markers, requests, persisted tool starts and results, child transcripts and files. Times below are single observations from **relaunch to the indicated terminal marker**, not time to detect a crash, recover a host or get an answer from a production provider.

| Cut | Observed after `--restore` | Time |
|---|---|---:|
| Two PTYs sharing a workspace and session directory, each streaming after a read | Launched both restores together, older path first. `PENDING_Red` became `DONE_Red` and `PENDING_Blue` became `DONE_Blue` in their respective PTYs. Each transcript contained one read in total. | 1.62 / 1.63 s |
| Parent, two parallel children and one grandchild all mid-response | The same three child IDs returned results. The parent reached `DONE_Main` after receiving both direct children’s markers. | 1.70 s |
| First `edit` acknowledged; only part of the second call’s arguments sent | At the cut, `note` had changed from `before` to `after`; `other` still said `initial`. The model received the first result and supplied a complete second edit. `other` became `changed`. Two edit starts and two change records total. | 1.52 s |
| Shell replacement interrupted between two writes | A read found `part` (four bytes), not the original `before` or the normal result `parttwo`. The driver saw `PARTIAL_FOUND`; no rollback or repair occurred. | 1.47 s |

The edit-stream cut was **before** the second built-in edit executed. The shell case deliberately wrote the first fragment and paused before appending the second. It demonstrates a surviving partial mutation, not a torn write inside OMP’s `edit` implementation.

### A parent answer is not a join

The main session launched `Alpha` and `Beta`; `Alpha` launched `Alpha.Gamma`. Both launches had returned job IDs before the cut. The leaf agents had read the fixture. All three child transcripts had `session_init` records. Restoration added `restored-subagents` notices to the main and `Alpha` transcripts. Across the cut there were two `task` starts and two leaf reads total, with no second launch of either batch.

In one run the scripted parent answered at 1.55 s, **before** the endpoint received any restored child request. In the joined run, `Alpha` called `wait` and got `DONE_Gamma`; the main session called `wait` and got `DONE_Alpha` and `DONE_Beta`. Only then did the endpoint send `DONE_Main`. The latter run demonstrates result delivery, not just rediscovery of child files.

### Lost acknowledgement: one operation, two possible outcomes

The shell appended `op1` to an independent local ledger and paused before returning. At the kill the file contained one line and the transcript had a tool call but no result. On restore the endpoint received:

> Previous OMP process exited before this tool returned; its outcome is unknown.

- **Inspect:** the next call read the ledger and returned `op1`. One entry remained at the final marker (1.42 s).
- **Repeat:** the endpoint deliberately requested the same command under a new tool-call ID. It exited successfully. The ledger now contained two `op1` lines (1.65 s).

This was a **model-requested repeat**, not evidence that OMP automatically reran this shell call. Installed help (`omp://session-operations-export-share-fork-resume.md`, “CLI `--restore`”) also describes replay of interrupted batches. Do not assume every cut reaches the model first. Check the destination by stable operation ID and compare the intended change. If the result cannot be established, stop for reconciliation rather than retrying. An ID in a log alone does not enforce uniqueness.

### Controls and limits

Uninterrupted runs reached their markers in 2.35 s (read), 3.21 s (joined tree), 2.60 s (two edits), 2.48 s (two-part replacement) and 2.60 s (single append). These include fresh startup and the original work, unlike the restore timings. The shell controls skipped the artificial pause. After each recorded completion, killing and reopening with `--restore` produced no further trial request during the three seconds after the model label appeared. The same held after pressing Escape during a stream and observing a persisted abort, and for `--resume` after killing a streaming read turn. These are bounded observations, not indefinite guarantees.

No test replaced a host, lost a disk, severed SSH, recovered a live shell or connection, or exercised provider outages, isolated worktrees, managed patch/seal recovery or remote publication. The scripted endpoint tests continuation mechanics, not whether a real model will choose to inspect, wait or retry. Keep automatic replay off where a duplicate effect would matter.

</details>

## When to test a queue

**Proposal only.** Compare a supervised OMP batch with a repository workflow first. Count time to a verified result, including corrections and wasted work. If neither can finish an independent job after host loss, test a queue on disposable inputs with an approved spending limit.

```mermaid
sequenceDiagram
    accTitle: Proposed handoff between independent hosts
    accDescr: A coordinator claims a job, sends one attempt to a worker and verifies the returned artifact. Only the current owner may record completion before acknowledging the queue.
    participant Q as Queue
    participant C as Coordinator
    participant W as Worker
    participant S as Durable store
    Q->>C: Deliver job ID
    C->>S: Claim current generation
    S-->>C: Attempt ID
    C->>W: Assign revision and brief
    W-->>C: Return artifact and digest
    C->>S: Verify and commit if still owner
    S-->>C: Completion recorded
    C->>Q: Acknowledge job
```

- [SQS can redeliver](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues-at-least-once-delivery.html). Acquire capacity first. Visibility extensions reduce duplicate work but don’t prove ownership. On redelivery, verify a completed result instead of running it again.
- Bind the job ID to the submitter, repository, revision, brief digest and required checks. Keep secrets out of messages. Store private artifacts independently of the worker. Validate each platform separately: the Linux runner assumes cgroup v2 and `flock`.
- Only the coordinator may change ownership. Authenticate the attempt and reject stale generations even if they know the latest version. [Conditional writes](https://docs.aws.amazon.com/AmazonS3/latest/userguide/conditional-writes.html) prevent races, not unauthorized writes. Keep the record through retention, quarantine, redrive and backup recovery. Reject expired IDs.
- Race two workers, interrupt takeover and lose the reply after completion. Require one winning result, no stale overwrite and no false pass. Quarantine repeated failures. If ownership is ambiguous, stop.

Keep publication outside this protocol. A trusted verifier must reproduce the checks on the exact candidate. Serialize by destination and compare the prior target and publication ID before retrying. A queue cannot guarantee exactly-once deployment.
