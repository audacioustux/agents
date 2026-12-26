# How OMP runs a change

Use one OMP session for one change. Split independent work into local tasks. If several patches need a single reviewable revision, use the [supervised delivery experiment](#supervised-delivery-experimental) on a trusted Linux checkout.

[Model settings](../../.omp/agent/config.yml) · [Recovery](recovery-trials.md) · [Benchmarks](benchmarks.md) · [n9 host](https://github.com/audacioustux/tux.bd/tree/main/nodes/n9)

## Inside a session

```mermaid
flowchart TB
    accTitle: Local OMP execution and model routing
    accDescr: The main agent starts local tasks and sends updates to a read-only advisor. Their model requests all go through OmniRoute. Tools run on the host.
    subgraph local["Agent host"]
        main[Main · Opus] -->|delegates| task[Task · Opus]
        main -->|every 5 turns| advisor[Advisor · Astra]
    end
    main -->|default| gateway[OmniRoute]
    task -->|task| gateway
    advisor -->|advisor| gateway
```

These are the [portable defaults](../../.omp/agent/), not a claim about every session. OMP chooses a model and effort. OmniRoute chooses the upstream account. Tool execution stays with the agent unless a command explicitly sends work elsewhere.

- **Advisor.** The [Engineering watchdog](../../.omp/agent/WATCHDOG.yml) uses the advisor role and watches only the main session. It can read, search and send notes. Interactive work doesn’t wait for its backlog. [Print mode can wait at exit](https://github.com/can1357/oh-my-pi/blob/main/docs/advisor-watchdog.md).
- **Astra.** Only the slow, plan and advisor roles are assigned to it, and no configured fallback chain names it. One exception is built into OMP: if both judge models fail, a judgment falls back to the session's active model, which is Astra while planning.
- **Fallback.** For the default role, try Opus, then Sonnet when eligible. A large context can rule out a fallback. Three session retries do not cap HTTP attempts. All configured routes need the same gateway.
- **Review.** An advisor note isn’t an independent assessment of a finished patch. Follow the [review rule](../../.omp/rules/reviewer-gate-around-commits.md) and any stricter project requirements.

## Supervised delivery (experimental)

```mermaid
flowchart TB
    accTitle: Combining independent edits before acceptance
    accDescr: Two writers start at one revision. The operator combines their patches, obtains independent review and runs checks against that same candidate. Acceptance moves a private ref only.
    base[One clean revision] --> workerA[Writer A]
    base --> workerB[Writer B]
    workerA -->|patch| candidate[Combined commit]
    workerB -->|patch| candidate
    candidate --> review[Fresh review]
    candidate --> check[Project checks]
    review -->|approved| accept[Operator accepts with receipt]
    check -->|receipt digest| accept
    accept -->|advances| ref[Private Git ref]
```

[PR #104](https://github.com/audacioustux/agents/pull/104) is a separate experiment. Its [operator guide](https://github.com/audacioustux/agents/blob/d289f6ea8ee96570cc7a76751c6dbd15df7d4dbd/delivery/README.md) reports interactive `start` tests on OMP 19.8.4, not n9’s 19.8.6. Scheduled `run` uses a pinned SDK. One Bun process starts workers as capacity frees up.

| Decision | Rule |
| --- | --- |
| Start | Keep the exact assignment list private. Use a clean, trusted clone. Separate workspaces are not a sandbox. Budget builds separately from workers. |
| Retry | The scheduler retries a confirmed quota rejection before work, not a partial answer. After interruption, [reconcile claims](recovery-trials.md#managed-delivery) first. |
| Review | Use a different model from the writer. Review the combined commit separately. A reviewer in the writers’ batch sees only the base. |
| Check | Use local checks unless the executor supplies the exact source SHA in `REMOTE_HEAD`. The [tux.bd client](https://github.com/audacioustux/tux.bd/blob/main/roles/remote/remote.py) lacks that contract. A zero exit alone won’t pass. |
| Correct | Reject the candidate, replace only faulty assignments under new names, then rebuild, review and check. Stop after one unsuccessful correction round. This is operator policy. |
| Publish | A new check invalidates the old receipt. Acceptance moves only `refs/omp-delivery/accepted`. Publishing needs separate permission and confirmation at the destination. |

## Do we need another scheduler?

Not for the measured workload. In [paired trials](benchmarks.md), neither OMP nor the retired Relay queue consistently finished first. Use OMP for supervised work and GitHub Actions for repository events. Consider a [cross-host queue](recovery-trials.md#when-to-test-a-queue) only if another machine must finish work after the submitting host disappears.
