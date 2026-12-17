# Carrying events

The protocol (events, charters, a feature's states) is the same in every phase. Only the carrier changes.

| Phase | Carrier | Needs |
|---|---|---|
| 0 | structured thread messages; the log is the feature's notes file, `docs/plan/NOTES-<feature>.md` on its branch; the train's thread keeps the lease ledger | nothing new |
| 1 | anydrop: `emit`, `send`, `recv` at turn boundaries and in hooks | fabric F0 to F3 on prod; the hosts allowed (below) |
| 2 | anydrop held streams: `listen` under Monitor; wakes for serverless seats | F4a, F4b |
| 3 | the arbiter and dispatcher as code seats on anydrop; relay's `--after` and `decide` hooks retired | F5 |

## On anydrop (Phases 1 to 3)

**The project.** One anydrop project per product. The owner admits each seat once: `anydrop agent init --seat
builder-2` on the seat's executor, then add, compare the words and hand back the card on the project page (fabric
flows §2). Each seat opens its log with `anydrop stream open log`; the arbiter also opens `grants`. Every seat has an
inbox.

**Who hears whom** (listener certificates, granted by each log's writer):

| Seat | Hears |
|---|---|
| steward | every log |
| builder-n | `arbiter/grants`, `train/log`, `deployer/log`, `watchdog/log`, the logs of reviewers it asked |
| reviewer-n | the log of the builder it reviews (passed to it with the ask, narrowed to 2 days) |
| train | the reviewers' and builders' logs |
| deployer | `train/log` |
| watchdog | every log |
| owner | every log, by default (fabric decision 18) |

Keep a room to about ten seats: every change of a stream's listeners costs its writer a new epoch (fabric §5.2),
and a stream takes at most 32 listeners.

**The commands** (fabric F2's verbs):

| To | Run |
|---|---|
| log a decision | `anydrop emit log decision --data '{"feature":"f4a-listen","what":"…","why":"…","alternative":"…"}' --cause arbiter/grants:88` |
| mark a slice ready | `anydrop emit log slice.ready --data - --cause builder-2/log:40 < slice.json` |
| ask for a review | `anydrop send reviewer-1 review.asked --data '{…}' --cause builder-2/log:41` |
| let the reviewer read your log | `anydrop pass builder-2/log reviewer-1 --for 2d` |
| answer an ask | `anydrop emit log review.verdict --data '{…}' --cause builder-2/log:41 --re inbox:17` |
| hear what's new | `anydrop recv --json`, then `anydrop ack <log> <seq>` for what you acted on |
| walk back | `anydrop trace train/log 88` |

`--cause` names only what this seat has read or written; run `recv` first. Exit codes follow the command's own:
branch on them, not on wording.

**Hearing, by executor:**

| Executor | Phase 1 | Phase 2 |
|---|---|---|
| Claude Code on the laptop or under relay | `anydrop recv` in a `SessionStart` hook (its stdout becomes context) and a `Stop` hook (exit 2 keeps the turn going with the events) | `anydrop listen` under Monitor; `anydrop recv --wait` in an `asyncRewake` hook |
| A cloud project thread | `anydrop recv` at the start and end of each turn | the dispatcher holds `listen` for the seat and starts or messages a session when an event arrives |
| A code seat (daemon) | `recv` on a timer | `listen` held open; a wake URL if it is serverless |
| A CI job | `recv` per run | the same |

An idle seat holds no session (TheGrid's A10): the dispatcher starts one when an event arrives for it.

## Before anydrop answers (Phase 0, and every outage)

- **An event is a thread message** whose first line is `event <type> <feature>` and whose body is the envelope.
  `causes` name earlier messages by thread and id, or commits by sha.
- **The log is `docs/plan/NOTES-<feature>.md` on the branch**, beside the brief: one line a decision (date, what, why, the alternative) and one a
  checkpoint (sha, next step). It is the decider's record, as the anydrop log is.
- **Leases** are asked of the train's thread, which already serialises landing; its reply is the grant.
- **The watchdog's duties fall to the steward** until the watchdog runs as code: a pass over open items each turn.
- **A relay job's `FINAL` section is its events:** the seat that queued the job posts them.

When anydrop stops answering mid-flight (the command's exits 69 and 75): retry with the command's own backoff;
after 15 minutes post the event in its Phase 0 form, and emit it on anydrop once it answers, with
`"replayed": true` in its data. Readers drop a replay whose (feature, type, sha) they already hold. Git never
depends on anydrop: the branch, its pull request and its notes file are always enough for any seat to go on.

## Before Phase 1

- **Network.** Cloud sessions reach anydrop only if `anydrop.me` and `stage.anydrop.me` are allowed in the cloud
  environment's network settings; relay's sandbox needs the same hosts.
- **Seat keys.** On the laptop, the command's 0600 seat file, under a deny rule for every other seat's session. In a
  cloud environment, its secrets, which every session in that environment can read: one environment per trust
  level, never a builder's and the deployer's together.
- **Cost.** The project's day cap (2,000 events) bounds a storm. A seat polling in a tight loop costs more than its
  events: keep to the command's `poll_after` floor, and measure before more than ten seats listen.
