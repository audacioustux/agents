# Events: contract 1

One event is one fact or one ask. It is the only thing seats send each other.

## The envelope

On anydrop this is the event's sealed text (fabric §2.2): the type, the contract's version, `causes`, `re` and
`data`. In Phase 0 it is the body of a thread message whose first line is `event <type> <feature>`.

```json
{
  "type": "review.verdict",
  "contract": 1,
  "causes": [{"log": "builder-2/log", "seq": 41}],
  "re": {"log": "reviewer-1/inbox", "seq": 17},
  "data": {
    "feature": "f4a-listen",
    "repo": "nobinalo/anydrop.me",
    "sha": "9f1c2e4…",
    "read": "9f1c2e4…",
    "pr": 212,
    "verdict": "reject",
    "findings": [{"path": "api/src/project/listen.rs", "line": 88, "problem": "a nudge after close is lost"}],
    "tier": "strong",
    "model": "claude-opus-5-5",
    "cost_usd": 1.84
  }
}
```

- **`data` holds references, never contents:** a sha, a pull request, a path and line, a link to a gate's output. A
  reader that needs the diff fetches it from git.
- **`causes` is required** on every event but the owner's own `feature.proposed`. Name every event you acted on;
  `anydrop trace` and retros walk them.
- **`feature`** is on every event about a feature: readers fold by it.
- **A reader meeting a higher `contract`** skips the event and logs a `decision` saying so. A new field is not a new
  contract; a changed meaning is.

## The types

"Log" is the emitter's own stream (`<seat>/log`); "inbox" is the named seat's inbox.

| Type | From | To | `data` beyond feature and repo | Moves the feature |
|---|---|---|---|---|
| `feature.proposed` | owner, steward | log | `intent` (quoted, dated), `priority` | → proposed |
| `brief.ready` | steward | log | `brief` (path@sha), `budget_usd`, `paths`, `numbers` (shared resources it takes), `security` (bool) | → briefed |
| `brief.questions` | builder | steward's inbox | `questions[]`, `risks[]`, `missing_acceptance[]` | |
| `brief.verdict` | reviewer | log | `verdict`, `findings[]` | |
| `lease.asked` | builder | arbiter's inbox | `resource` (`feature:<id>`, `schema-step:dropsite:6`…), `ttl` | |
| `lease.granted`, `lease.refused`, `lease.expired` | arbiter | `arbiter/grants` | `resource`, `holder`, `fence` (only rises), `until` | → claimed, on the feature's lease |
| `lease.released` | holder | log | `resource`, `fence` | |
| `checkpoint` | builder | log | `branch`, `sha`, `notes` (path@sha), `next`, `spent_usd` | |
| `slice.ready` | builder | log | `pr`, `sha`, `base`, `lines`, `paths`, `gates` (link and result at `sha`), `red_first` (link) | → reviewing |
| `review.asked` | builder | reviewer's inbox | `pr`, `sha`, `tier`, `brief` | |
| `review.verdict` | reviewer | log | `verdict` (accept, reject, escalate), `read` (the sha its checkout was at), `findings[]`, `checks[]`, `tier`, `model` | → queued, or → building; `read` ≠ `sha` is no verdict |
| `train.queued`, `train.gated`, `train.landed` | train | log | `batch` (shas), `gates` (link), `tip` | `train.gated` → staged, with `deploy.done` |
| `train.bounced` | train | log, and the builder's inbox | `sha`, `reason` (conflict paths, or the failing stage) | → building |
| `deploy.done`, `deploy.failed` | deployer | log | `env`, `sha`, `smoke` (link and result) | → staged, → released |
| `verify.result` | builder | log | `env`, `pass`, `evidence[]` (frames, numbers, links) | → released, → closed |
| `decision` | any seat | log | `what`, `why`, `alternative` (the strongest, and why it lost) | |
| `escalation` | any seat | its `answers_to` inbox | `question`, `options[]`, `recommended`, `blocks[]` (what waits on it) | → blocked |
| `approval` | owner; steward inside its charter | log | `choice`, and `re` the escalation | → building |
| `stalled` | watchdog | log, and the holder's inbox | `item`, `holder`, `since`, `deadline` | → stalled |
| `stop-the-line`, `line-clear` | watchdog, or any seat with evidence | log | `where` (main, stage), `check`, `suspect` (sha) | halts the train |
| `feature.closed` | builder | log | `spent_usd`, `lead_time`, `review_rounds`, `bounces`, `retro[]` | → closed |
| `retro.rule` | steward | log | `rule`, `owner` (the skill or doc), `pr` | |

## Who reacts to what

| Event | Reacts | With |
|---|---|---|
| `feature.proposed` | steward | `brief.ready`, or an `escalation` to the owner when the intent is unclear |
| `brief.ready` | dispatcher, then the builder it starts | `brief.questions`, then `lease.asked` |
| `lease.granted` (the feature) | builder | the first `checkpoint` |
| `slice.ready` | builder | `review.asked` at the tier the diff needs |
| `review.asked` | reviewer | `review.verdict` within its deadline |
| `review.verdict` accept | train | `train.queued` |
| `review.verdict` reject | builder | a new `slice.ready`, findings answered |
| `train.bounced` | builder | a rebased `slice.ready` |
| `train.gated` | deployer | `deploy.done` stage |
| `deploy.done` | builder | `verify.result` there |
| `escalation` | its addressee | `approval`, or an `escalation` one level up |
| `stalled` | the holder; after its deadline, the holder's `answers_to` | a `checkpoint`, a `lease.released`, or a reassignment |
| `stop-the-line` | every builder; the suspect slice's builder owns the fix | no landing until `line-clear` |

## Folding a feature

A feature's state is the fold of its events, in causal order, through the state machine in SKILL.md. An event whose
move isn't allowed from the current state changes nothing: log a `decision` naming it ("refused train.landed for
f4a-listen: no accepted verdict at 9f1c2e4") and go on. Fold again from the start after a gap; never patch a state
by hand.
