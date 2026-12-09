# Plan: dispatchers that cost what their own work costs

Status: proposal, for the owner's review. Nothing here is built yet.

## The problem, measured

On one laptop with a dozen projects under `~/.local/state/relay`, three dispatchers
(`relay dispatch serve`) were measured on 8 Dec:

- each at 24-25% of a core, averaged over an hour of their life; together 84% of one
  core over a 10 s sample, while their projects mostly waited;
- together 939 MB read through `read(2)` in 20 s (about 47 MB/s);
- 11,538 files under the projects' `bus/session/`, never pruned.

Two costs multiply:

1. **What a pass reads.** `tick()` folds this project's world up to four times
   (`ctx.world()`) and every other project's up to three times (`ctx.neighbours()`,
   which `World::peek`s each one: its checkpoint, then its bus since). The installed
   binary still opens every bus file at every fold; `main` already skips a file whose
   inode and length match the last read (`bus::read_file`'s fast path), but is not
   installed.
2. **How often a pass runs.** The doorbell watches every project's `bus/` and
   `bus/session/`. A running session appends to its file continuously, so every
   dispatcher wakes for every session on the machine, then does (1). And a pass holds
   the machine-wide `seats.lock` while it folds, so passes queue behind each other.

What a pass needs from a neighbour is small. `Room::of` (`relay/src/systems/dispatch/room.rs`)
takes from each other world only:

- the seat each live runner's job holds (`Job::seat`, with `runner_alive()`);
- the seats its `agent:` sessions hold (`World::seats`, `SessionSeat::held`);
- its compiling units (`compiling_units()`) and whether it lingers (`lingering()`);
- its jobs in line for the compiling pool, by `waiting_since`;
- what it knows of the accounts (`World::accounts`, merged by `hear_accounts`).

Only `view watch --everywhere` shows neighbours' jobs in full, and it is on demand.

## Steps, each measured before the next

### 0. Install `main`, at a quiet moment

`main` has the bus fast path. It also bumps `FOLD_VERSION` (#81), and old and new
binaries rewrite each other's `world.json` until the old processes end (seen on 7 Dec:
each rewrite forces the other side's next fold to start over). So: install when few jobs run; dispatchers restart
themselves onto it; supervisors of running jobs end with their jobs.

Gate: dispatcher CPU and `rchar` over 10 minutes, against the numbers above.

Done 9 Dec 00:08. With the old processes nearly gone (00:57), per dispatcher: CPU from
about 25% to about 15% of a core, reads from about 300 to about 170 MB per 20 s. Resident
memory rose from about 65 to about 155 MB each, which is to be explained before step 2
adds anything kept in memory.

### 1. One fold per pass

`tick()` loads the world and the neighbours once and passes them down (`unhold`,
dispatch, booking), instead of each part reloading. No change in behaviour; three to
four times fewer folds per pass.

Gate: unit tests unchanged; the same measurement.

### 2. A summary for the neighbours

Each project writes `<state>/room.json` beside `world.json`, atomically and only when it
changes: the six things above, with the bus marks (`Offsets`) the fold had reached, and
its own `version`. It is written where `world.json` is (`World::load`), by whichever
process folds.

`Neighbours::read` reads `room.json` instead of peeking at the world, and falls back to
`World::peek` for a project whose summary is missing (an older binary), unreadable, of
another version, or behind its bus for more than a few seconds (no process of that
project is folding). Liveness stays the reader's: a summary carries a runner's pid and
start time, and the reader checks them, as `runner_alive()` does today.

No `FOLD_VERSION` bump: the summary is a separate file, so old and new binaries coexist
(old ones never read it; new ones fall back for projects that do not write it).

Correctness: seats are taken only under `seats.lock` (a dispatch pass's `Started`, a
decision's booking). The rule that keeps them single: whoever takes a seat folds and
writes its `room.json` with it before releasing `seats.lock`, so the next holder of the
lock reads it. A seat freed (a runner ended) may then show as held until its project
next folds, which is the safe side: a start waits a pass. Tests: `Room` built from
summaries equals `Room` built from the worlds, over the existing fixtures and generated
ones; and a test that two projects booking in turn never share a seat.

Gate: the same measurement, and the flow tests on a host with user namespaces.

### 3. Wake for what concerns this project

The doorbell watches this project's `bus/` and `bus/session/`, and the other projects'
`room.json` files, not their buses. A neighbour then wakes this dispatcher only when its
seats, line or account readings change.

Within the project, a session's stream lines still wake its own dispatcher. If the
measurement after step 3 shows that matters, a later step can wake only on the events
that change a plan (a run's end, a reading), not on stream output.

Gate: the same measurement; a seat freed in one project still starts the next job in
another within a pass (a flow test for it).

### Later, separately

- Prune or archive old `bus/session/` files (a gc rule for ended jobs), so a cold fold
  does not grow with history.

## What it should come to

A dispatcher's pass reads its own new events and a few KB per neighbour, and runs when its
project or a neighbour's holdings change. Expected: well under 5% of a core per idle
dispatcher, and reads in KB/s rather than tens of MB/s. The gates above say whether it
does; each step can stop or be reverted on its own.

## Rollout

Steps 1-3 go one pull request each, reviewed and merged in order, each installed and
measured for a day before the next. Builds and tests run on a worker, not on the laptop.
