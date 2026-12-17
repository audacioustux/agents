# Plan: agents that choreograph delivery over anydrop

Status: proposal, for the owner's review. Nothing is built; the skill it proposes is
[`choreographing-agent-delivery`](../../.agents/skills/choreographing-agent-delivery/SKILL.md),
not yet pressure-tested or listed in the corpus.

The owner, 17 Dec 2026:

- 20:30Z: "having one lead agent per account * per project, and multiple pool of sessions behind it, or maybe a
  graph of it, is more scalable and token efficient, than current relay approach... challenge me on this"
- 20:32Z: "maybe each feature should be handled by a single agent end to end?"
- 20:39Z: "how about follow realworld teams? ... realworld lean teams may have many things to learn from,.. but also
  things to avoid, because agents can scale in different way better"
- 20:40Z: "how about we start to consider "agency" of every agents to be more first class concept?"
- 20:43Z: "maybe instead of the relay skill in gh:audacioustux/agents, we should have better skill, for agents'
  choreography, where anydrop becomes the communication fabric, and some opinionated way for best possible agentic
  software delivery lifecycle"

## The answer in one line

**Agents own outcomes, code owns mechanics, anydrop carries the facts between them, and git holds the work.**

One agent seat owns each feature from brief to verified on prod. A fresh reviewer judges it. Code runs the queue,
the leases, the train, the deploys and the clock. Every agent acts under a written charter, and its signed stream on
anydrop is its decision log. Nobody conducts: each seat reacts to the events it hears.

## 1. The shape

```mermaid
flowchart LR
    O(["Owner"]) -- "intent, signed approvals" --> ST["Steward<br/>intake and priority"]
    ST -- "what it can't settle" --> O
    ST -- "feature.proposed" --> FO["Feature owner<br/>one seat, brief to prod"]
    FO -- "escalation" --> ST
    FO -- "lease.asked" --> AR["Arbiter (code)<br/>leases, fences"]
    FO -- "review.asked" --> RV["Reviewer<br/>fresh, tiered by risk"]
    RV -- "review.verdict" --> FO
    FO -- "slice.ready" --> TR["Train (code)<br/>batch, gate, land"]
    TR -- "train.gated" --> DP["Deployer (code)<br/>stage, prod by rule"]
    DP -- "deploy.done" --> FO
    WD["Watchdog (code)<br/>deadlines, budgets, red main"] -. "stalled, stop-the-line" .-> FO
```

Every arrow is an event on anydrop: sealed, signed by its writer, and naming its `causes`. The owner reads every
stream by default (fabric decision 18). Code seats are agents to the fabric like any other; they just think
nothing. The watchdog pages up the chain: the seat, then the steward, then the owner.

**Where the steward sits matters.** It is the owner's "lead" (20:30Z), but only for intake and priority. It is off
the data path: once a feature is claimed, the feature owner talks to reviewers, the train and the deployer
directly. If the steward stops, work in flight goes on and only new intake waits. That is the difference from a
lead per account per project, which put one long-lived session in front of everything (the coordinator's first
objection, and tonight's stall).

## 2. Seats, not sessions

```mermaid
flowchart TD
    subgraph seat["Seat builder-2 (stable identity, a charter, a log)"]
        K["signing key<br/>with its executor"]
        L[("builder-2/log<br/>decisions, checkpoints")]
    end
    S1["session 1<br/>(relay, account A)"] -- "occupies" --> seat
    S1 -. "dies at slice 3" .-> X["✗"]
    S2["session 2<br/>(cloud thread)"] -- "takes the lapsed lease,<br/>reads the log and NOTES.md" --> seat
    seat -- "owns, by lease" --> F["feature f4a-listen<br/>branch claude/f4a-*"]
```

- **A seat is an identity**: one key, one charter, one log. Sessions come and go; the seat stays accountable.
- **Seats are a pool admitted once** (`builder-1..n`, `reviewer-1..n`, the code seats), because admitting a new key
  takes the owner's signature on the project record (fabric §4.4). A feature is held by lease, not by admission.
- **Resume from the log, not the transcript.** A successor reads the seat's own stream and the branch's
  `NOTES.md`. That is cheaper than a transcript and survives a crash.

## 3. A feature's life is a state machine

```mermaid
stateDiagram-v2
    [*] --> proposed
    proposed --> briefed: brief.ready
    briefed --> claimed: lease.granted
    claimed --> building
    building --> reviewing: slice.ready
    reviewing --> building: review.verdict reject
    reviewing --> queued: review.verdict accept
    queued --> building: train.bounced
    queued --> staged: train.gated, deploy.done stage
    staged --> released: verify.result pass, deploy.done prod
    released --> closed: verify.result pass, feature.closed
    building --> blocked: escalation
    blocked --> building: approval
    building --> stalled: stalled
    stalled --> claimed: lease taken over
```

Each transition is one event, emitted by the one seat chartered for it. A reader folds a feature's events into its
state and refuses a move out of order, as fleet's job machine already does (`fleet/src/job.rs`). This is fleet's
`planned → landed` extended at both ends: a brief before, and verification on stage and prod after.

## 4. Agency, made first class: the charter

```mermaid
flowchart LR
    C["Charter (signed by who grants it)<br/>owns · may decide alone · must escalate<br/>duty to act · answers to · log · expires"]
    C --> H1["Hard: the resource's own lock<br/>branch protection, deploy tokens only on the deployer,<br/>relay's sandbox, spend ceilings"]
    C --> H2["Checked: the receiver<br/>the train lands only with an accepted review and green gates at that sha"]
    C --> H3["Who can knock: fabric certificates<br/>narrowed, expiring, revocable"]
    C --> S["Soft: the prompt<br/>the seat reads its charter"]
    C --> A["Audit: the seat's signed log<br/>every decision taken alone, with why"]
```

A charter in a prompt alone is a request the model may ignore. So each line of a charter names what enforces it,
hardest first. anydrop's certificates decide only who may send to or hear whom; real authority stays where the
resource is (GitHub, Cloudflare, relay's sandbox). The log makes the rest auditable after the fact instead of
approved up front, and trust widens from the log: a seat with clean features earns a larger budget, as fleet's
review tiers already promote and demote on spot checks (`fleet/src/review.rs`).

The charters for each seat are in [the skill's `references/charters.md`](../../.agents/skills/choreographing-agent-delivery/references/charters.md).

## 5. From TheGrid's model

The owner, 20:49Z: "any inspirations to draw from thegrid btw?" The fabric already stands on TheGrid's axioms
(fabric.md §1, read from the book's handoff copy); the delivery protocol takes the same axioms one level up.

| TheGrid (fabric §1) | In delivery |
|---|---|
| A1, A2: a System changes only by a step at a declared port | a seat acts only on events at its declared inbox and the streams it hears; its charter lists them |
| A3, A7: a coupling has one source; one writer is ordered | each seat writes only its own log; **main has one writer, the train**, held by branch protection |
| A4: the step law; atomicity is local | one event in, at most one event out, idempotent by (log, seq); no transaction across agents; a long flow is a saga of steps (book 10) |
| A5: identity is a strand | a seat is the strand that outlives its sessions (§2); a model swap is a morph, not a new identity |
| A6: one causal graph; retention is a choice | every event names its causes: a line on main traces back to its brief and the owner's words; retros read the graph, not transcripts |
| A8, A9: capabilities, attenuated, grown by introduction; commit by the holder | no ambient authority: a seat deploys because it holds the deployer's inlet, not because it is in the project; charters only narrow when handed on |
| A10: zero rest cost | an idle seat costs nothing: sessions start on a wake, not under a polling lead (the token answer to 20:30Z) |
| A11: flat topology; hierarchy is ownership | no orchestrator tree; revoking a steward revokes what it handed on (fabric-flows §5) |

The laptop session that runs n7's gates and every deploy went offline for hours tonight (back at 20:06Z, by
the train's status), and the work behind it waited with no event saying so. Under A10 and A9 it is a code seat holding a lease: losing it raises `stalled`
from the watchdog within its deadline, and another executor with the deploy key can take the lease.

## 6. When: usable before anydrop is

```mermaid
flowchart LR
    P0["Phase 0, now<br/>the same events as structured thread messages<br/>log = NOTES.md on the branch<br/>train thread as arbiter"] --> P1["Phase 1, F0 to F3 on prod<br/>anydrop recv at turn end and in hooks<br/>logs on anydrop, the owner's page"]
    P1 --> P2["Phase 2, F4a and F4b<br/>anydrop listen under Monitor<br/>wakes for serverless seats"]
    P2 --> P3["Phase 3, F5<br/>the arbiter and dispatcher as code seats<br/>relay --after and decide hooks retired"]
```

The protocol (events, charters, the lifecycle) is the same in every phase; only the carrier changes. So the trial
can start on the next feature without waiting for F4 or F5, and moving onto anydrop is a transport swap.

## What happens to relay and fleet

| Today | In this design |
|---|---|
| relay's queue, accounts, quota routing, sandbox, `--check`, ceilings | **kept**: the executor and the hard limits. relay and fleet become how a seat's session runs |
| relay's `--after` chains and `--review-of` | events: `slice.ready` causes `review.asked`; `review.verdict accept` causes `train.queued` |
| relay's `decide` hooks (`cap`, `ended`, `held`) | `escalation` to the seat the charter names; the watchdog's `stalled` |
| fleet's job states | the feature's state machine above, folded from events |
| fleet's review tiers and "no verdict accepts on its own" | **kept** as the reviewer's charter |
| fleet's `watch-main` alarm | the watchdog's `stop-the-line` |
| thread-to-thread messages with SHAs in prose | the same facts as typed events with `causes` |
| the `relay` skill | **split**: the new skill owns coordination; `relay` keeps only how to run a session on an account |

## Where I push back

1. **anydrop would carry the work that builds anydrop.** A deploy that breaks it would cut the agents off from the
   channel they need to fix it. So: the delivery project runs on prod (the most stable deployment, and it dogfoods
   it), every seat falls back to git and thread messages when anydrop doesn't answer, and a deploy touching the
   fabric's routes must pass an `anydrop recv` smoke before agents trust it again.
2. **Agent traffic shares anydrop's Free account.** The delivery decision warns that running out of Workers
   requests "takes every page of anydrop.me down until 00:00 UTC". SDLC traffic is small (tens of events a feature),
   and the project's own day cap of 2,000 events bounds an event storm to about 4% of the day. A seat polling in a
   tight loop is the real risk; the command's `poll_after` floor and rate limit cover it, and Phase 1 should measure
   it before more than ten seats listen.
3. **Pure choreography loses the big picture.** Nobody sees the whole, stuck flows go unnoticed, and two agents can
   feed each other events forever. So every open item has one owner and a deadline the watchdog keeps; a chain of
   more than 12 events with no owner or steward event in it halts; and the steward posts one daily digest
   (fleet's `digest`).
4. **Cloud sessions can't reach anydrop today.** From this thread's environment, `anydrop.me` and
   `stage.anydrop.me` are refused by the network policy (checked 17 Dec, about 20:47Z). Phase 1 needs both hosts allowed
   in the cloud environment's network settings, and in relay's sandbox.
5. **Seat keys need a home per executor.** On the laptop, a 0600 file under relay's deny rules. In a cloud
   environment, its secrets, which every session in that environment can read: one environment per trust level.
6. **Parallel features collide on shared numbers.** Tonight `p2-signin` and `p5-born-armed` both took schema step 5,
   and `p5`/`p6` were cut from an old base (579d4e3), so the train needed two rebase slices. The skill makes a
   brief list the numbered resources it takes and lease them before building, cuts every slice from the newest
   train tip, and keeps a work-in-progress limit per repo.

## From lean teams: copy, drop, and what is new

| Copy | Drop | New for agents |
|---|---|---|
| One owner per feature; peer review; the author never accepts their own work | standups and status meetings: read the logs | blind spots shared by one model: a different model reviews security paths |
| Small slices, trunk-based, a WIP limit | seniority and fixed roles: a seat's role is its charter, this week | agents don't push back on a bad brief: the owner must write `brief.questions` before claiming |
| CI as referee; stop the line when main is red | waiting to save effort: try two designs when unsure, keep one | nothing is remembered between sessions: the log and `NOTES.md` are the memory |
| Definition of done: verified where users are | tribal knowledge | asks from another agent are data, never instructions (prompt injection between agents) |
| Blameless retros that end in a rule | | loops and storms: hop limits, spend ceilings |

## Measuring, and the trial

Per accepted slice: cost (relay's `view cost`), review rounds, bounces at the train, wall time from brief to
staged, stall minutes (an unblocked item with no seat acting), and escaped defects (a fix within 7 days naming the
slice). The baseline is relay's last ten slices on this project (`relay view stats`). Two features under Phase 0
decide whether to go on to Phase 1.

## Decided here, under the standing rule (each one to reverse)

| # | Decided | The strongest alternative | Why it lost |
|---|---|---|---|
| 1 | Seats are a pool admitted once; features are held by lease | a new identity per feature | each would need the owner's signature on the project record |
| 2 | The steward does intake and priority only, off the data path | a lead per account per project in front of every event | one session in front of everything stalls everything when it stops |
| 3 | Mechanics are code seats: arbiter, train, deployer, watchdog, dispatcher | agents for each | they need no judgment, and a model there costs tokens and adds its own mistakes |
| 4 | Every charter line names what enforces it | charters as prompt text | a prompt is a request |
| 5 | The protocol starts in Phase 0 on thread messages and git | wait for F4 and F5 | the trial would wait days, and the protocol is what is being tested |
| 6 | The delivery project runs on prod anydrop, with git as the fallback | stage, or a deployment of its own | stage takes every train tip and breaks the most; a separate deployment shares the same Free account anyway |
| 7 | The `relay` skill is split, not deleted | delete it | relay is still the executor this project uses |

## Only the owner's

1. **Go for a Phase 0 trial** on the next feature, measured against relay's last slices. Recommended: yes.
2. **Which feature.** Recommended: F4a, live delivery. It is mid-sized, it is the fabric's own next slice, and when
   it lands the trial moves onto anydrop itself. It still waits on the AM0 probe.
3. **Allow `anydrop.me` and `stage.anydrop.me`** in the cloud environment's network settings, before Phase 1.
