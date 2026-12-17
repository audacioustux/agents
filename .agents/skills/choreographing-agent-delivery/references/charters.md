# Charters

A charter is what a seat may do without asking, what it must not, and what it must not leave undone. It is granted
by whoever holds the authority (the owner, or a seat the owner chartered to grant), it expires, and it only narrows
when handed on.

## The shape

```yaml
seat: builder-2
role: builder
granted_by: steward            # narrowed from the owner's charter for stewards
owns: [feature f4a-listen (by lease), branches claude/f4a-*, stream builder-2/log]
may_alone:                     # decide, log a `decision`, go on
  - design choices inside the brief's acceptance and paths
  - open pull requests, run gates, ask for reviews, rebase its own branches
  - spend up to the brief's budget
must_escalate:                 # to `answers_to`, with options and a recommendation
  - changing the brief's acceptance or paths
  - going over budget
  - security paths without a strong-tier, other-family review
  - anything on prod, secrets, deleting data
duty:
  respond_within: 30m          # to an event addressed to it
  renew_lease_every: 1h        # while working
  checkpoint: every slice
  hand_back_after: 2h blocked
answers_to: steward            # the owner for charter questions
log: builder-2/log
expires: when the feature closes, or 7 days
```

## Each line names what enforces it, hardest first

| Layer | What it holds | Example |
|---|---|---|
| The resource's own lock | the action itself | only the train's identity can push main (branch protection); deploy tokens exist only in the deployer's sandbox; relay's sandbox has no push; relay's and fleet's spend ceilings |
| The receiver's check | evidence before acting | the train lands only a slice with an accepted verdict and green gates at that sha; the deployer ships prod only with the project's rule met |
| Fabric certificates | who may send to or hear whom | a builder holds an inlet to reviewers' inboxes and the train's, narrowed and expiring; it holds none to the deployer |
| The prompt | the seat's understanding | the seat reads its charter at the start of each session |
| The log | audit after the fact | every `decision` taken alone, signed, with its causes |

A line held only by the prompt is a request. Where it matters, move it up a layer.

## The seats

| Seat | Owns | May decide alone | Must escalate | Duty to act |
|---|---|---|---|---|
| **owner** (a person) | intent; the project's root key; the charters | anything | nothing | answer escalations the steward can't settle; the watchdog pages after its deadline |
| **steward** (model) | the backlog's order; briefs until claimed; the repo's work-in-progress limit | priority; who builds what, through the dispatcher; brief rewrites before a claim; settling `brief.questions` | the owner's goals, spend beyond the project's caps, anything irreversible, a prod step the project's rule doesn't allow | answer `brief.questions` and escalations within 1h; one daily digest |
| **builder-n** (model) | one feature, by lease; its branches; its log | as the shape above | as the shape above | as the shape above |
| **reviewer-n** (model) | one verdict | accept, reject with file:line findings, escalate; which checks to run | accepting on the small tier (it may only send back or escalate); anything outside the brief it reviews against | a verdict within its tier's deadline, or hand the review back |
| **arbiter** (code) | its grants stream | grant, refuse, expire leases by rule; one holder per resource; fences only rise | nothing: it has no judgment to use | answer each `lease.asked` |
| **train** (code) | main | land an accepted slice whose gates are green on the batch; bounce on conflict or red gates | a slice with no accepted verdict, or a red it can't attribute | land or bounce each `slice.ready` it accepts within one gate run |
| **deployer** (code) | the deploy keys | stage on every gated tip; prod as the project's rule allows | prod outside the rule; any failed post-deploy check | deploy, then smoke, then `deploy.done` or `deploy.failed` |
| **watchdog** (code) | deadlines and ceilings | `stalled`, `stop-the-line`, `line-clear`, expiring leases | nothing; it pages up the chain: the seat, its `answers_to`, the owner | check every open item each pass |
| **dispatcher** (code) | executors and their quota | which account or thread runs a seat's next session | a seat no executor can run | start a session when a seat has an event and no session |

For anydrop the owner's standing rule, 16 and 17 Dec, puts stage and prod steps in the deployer's "alone" column
as long as drops stay secure: a batch touching drop security, keys or E2EE paths ships to prod only with an
accepted strong-tier, other-family review in its causes.

## Trust widens from the log

A charter starts narrow and widens with a track record read from the seat's log, never from its own report:

- **Reviewers:** fleet's rule. A sample of small-tier passes is re-reviewed by the strong tier; a disagreement
  promotes that kind of work to the strong tier for good (`fleet/src/review.rs`).
- **Builders:** after features that closed with no escaped defect (no fix naming them within 7 days) and inside
  budget, the steward may raise the next brief's budget and response times. One escaped defect returns the seat to
  where it started.
- **Code seats** don't earn trust; their rules change by a reviewed pull request.
