---
name: writing-async-rust
description: Use when writing or reviewing async Rust — cancellation in `select!` or `timeout`, task handles, blocking offload, locks across await points, concurrency versus parallelism, or a stalled runtime.
uses:
  - name: writing-idiomatic-rust
    source: audacioustux/agents
  - name: handling-rust-errors
    source: audacioustux/agents
---

# Writing Async Rust

## Overview

An `async fn` returns a future. Its body runs only when polled, and it can be
dropped before the first poll or while suspended. An `.await` suspends only if
the awaited future returns `Pending`.

Distinguish the [future](https://doc.rust-lang.org/std/future/trait.Future.html#runtime-characteristics)
you poll from the work it represents. It might just wait for a task running
elsewhere. What happens to that task depends on the runtime and the handle.
Runtime specifics are as of tokio 1.53, async-std 1.13, smol 2.0.

## When to use

Use for:

- async functions, and review of them
- anything that races, times out, or selects between futures
- state held across an await point
- a runtime that stalls, or a task that never completes

Ownership and dispatch questions belong to `writing-idiomatic-rust`, and error types
to `handling-rust-errors`.

## Cancellation is the default, not the exception

Ask what gets dropped, what has already happened, and what cleanup still runs.
Dropping a pending future stops further polls of it. It does not roll back effects
or guarantee that a remote operation stops. Put synchronous cleanup in a guard’s
`Drop`, not after an await that may never return. Leaks bypass `Drop`.

In a [`tokio::select!`](https://docs.rs/tokio/1.53.0/tokio/macro.select.html#cancellation-safety)
loop, can you drop and recreate a pending operation without losing progress?
Check the specific API. A losing branch drops what it owns; if it only borrows a
future, the future survives.
The examples below describe Tokio's APIs. Check the actual operation and
runtime before transferring a cancellation guarantee to another reader.

- Tokio’s `AsyncReadExt::read` is cancel-safe: dropping it while pending consumes
  no bytes. `read_exact` may already have filled part of the caller’s buffer.
  Restarting loses the offset and can overwrite those bytes.
- [`read_to_end`](https://docs.rs/tokio/1.53.0/src/tokio/io/util/read_to_end.rs.html)
  can leave bytes appended to the caller’s `Vec`. A new call counts
  only what it appends, not the earlier progress. Neither it nor `read_exact` is
  cancel-safe.

If progress matters, create the future outside the loop, pin it if needed and
select on `&mut` until it completes. Then exit the loop or replace the completed
future. Alternatively, keep the offset yourself and use `read`.

## State held across an await

Anything alive across an await point lives inside the generated state machine, with
two consequences.

A future holding a non-`Send` value across an await is itself non-`Send`. This is
compiler-level: auto traits are derived over the generated state machine, whatever
executor eventually polls it. What is runtime-specific is only where you find out —
the error surfaces at a spawn site that requires `Send`, naming a type the author may
not have realised was held. Check the API, not the thread count: `tokio::spawn`
requires `Send` even on a current-thread runtime. `spawn_local` permits `!Send`
on a local executor. Neither proves that holding a guard across suspension is safe.

A blocking lock guard held across an await is the actual hazard, and it is worst
precisely where the `Send` error does not fire. The guard keeps the lock for the whole
suspension, so on a single-threaded runtime a second task waiting on that lock blocks
the only thread. Nothing else can run — including the timer driving a timeout meant to
bound it, which is why this failure presents as a total hang rather than an error.
Take what the lock protects, release it, then await.

So: std `Mutex` by default, an async lock only when the guard genuinely spans an await.
Tokio's own documentation is blunt about the first half — "Contrary to popular belief,
it is ok and often preferred to use the ordinary Mutex from the standard library in
asynchronous code" — because a blocking mutex around a short critical section that
never reaches an await is simpler and usually faster.

The second half is a requirement, not a preference. A std guard is not `Send`, so
holding one across an await makes the whole future non-`Send`. Under a spawn that
requires `Send` this is a hard compile error: `future cannot be sent between threads
safely`. Under `spawn_local` there is no such bound, so the same code compiles — and
then hits the hang above. The rule holds either way; only the enforcement differs.

Large values held across awaits inflate the state machine, which is allocated as a
whole. A future carrying a large buffer across several awaits pays for it at every
suspension point. Arguments count too: everything passed to an `async fn` is stored in
its future before the first poll, and a local with a `Drop` impl stays in the state
machine until its scope ends, even if it was last used before the await.

For a future created thousands of times a second, measure it. Assert
`size_of_val(&hot(args))` against a limit in a test, so growth fails review. Clippy's
pedantic `large_futures` flags futures over 16 KiB by default. To shrink one, end
large locals' scopes before the await, do argument processing in a plain `fn` that
returns `impl Future`, and move only what the async part needs into the `async`
block.

## Blocking

Rust has no preemptive async scheduler — tokio's own docs note that "since Rust does
not have a runtime, it is difficult to forcibly preempt a long-running task". Tasks
run until they yield at an await, so a blocking call stalls its thread and every other
task scheduled on that thread. The blast radius is the thread, not the process: on a
multi-threaded runtime other workers keep going, which is why this often degrades
throughput rather than stopping everything.

The symptom is characteristic: latency that degrades under load in code that is not
itself slow, because the queue behind the blocked thread grows while the profile
looks fine.

How long is too long? Alice Ryhl's rule of thumb for tokio is no more than 10 to 100
microseconds between awaits; Microsoft's guidelines arrive at the same range from the
cost of a task switch. Count the time between actual yields to the executor, not
between `.await` expressions. Awaiting a future that is already ready returns at once
without suspending, so a loop whose awaits all complete immediately is blocking, even
though every call in it is "async".

Move blocking and CPU-bound work to a facility built for it, and keep the async path
for waiting. The concept is general; the API is not, and std provides nothing here.
Tokio offers `spawn_blocking`, plus `block_in_place`, which is multi-threaded-only and
panics on a current-thread runtime. Other runtimes have their own, and some have no
equivalent at all. The rule is not "no synchronous code" — it is that nothing which
waits on the OS or occupies the CPU for a long time belongs on a thread other tasks
need.

Where the CPU work must stay on the task, insert a yield every few tens of
microseconds of work, such as every N items. Under tokio that is
`task::yield_now().await`, which tokio documents as a hint and not a guarantee. The
runtime may poll the same task again at once, and inside a `select!` whose other branch
completes first the yield does not reach the runtime at all. Correctness must not
depend on it; only fairness does.

## Concurrency is not parallelism

Ask **who polls the work**. With two fresh `async fn` futures, `a.await; b.await;`
leaves `b` unpolled until `a` finishes. To overlap them, `tokio::join!` polls both
on the same task — concurrent, not parallel. Use `select!` for a race or a bounded
stream for many operations.

With two [`tokio::spawn`](https://docs.rs/tokio/1.53.0/tokio/task/fn.spawn.html)
calls before either await, both tasks are already scheduled. Awaiting their
`JoinHandle`s in sequence orders **result collection**, not execution. The tasks
can overlap, even on one thread; parallel execution needs multiple workers and
is not guaranteed. Spawning and immediately awaiting each task inside a loop
still serialises the work.

Unbounded concurrency is the opposite failure. Spawning one task per item in an
unbounded input is a resource exhaustion path; bound it explicitly.

## Task lifetime

Keep a handle and observe the outcome. Dropping a Tokio or async-std `JoinHandle`
detaches the task: it can keep running, but you can no longer join it. Dropping a
smol `Task` cancels it; `detach()` consumes the handle to let it run. Neither
behaviour proves the task never ran.

In Tokio, `timeout(d, handle).await` drops the owned
[`JoinHandle`](https://docs.rs/tokio/1.53.0/tokio/task/struct.JoinHandle.html) on expiry, not the task. Use `timeout(d, &mut handle).await` to keep the handle. A timeout cannot
preempt a poll that never yields.

- For an [async task](https://docs.rs/tokio/1.53.0/tokio/task/index.html#cancellation),
  `abort()` requests cancellation. It can take effect while suspended or at the
  next yield; normal completion can win. Await the handle to know the task stopped.
- For [`spawn_blocking`](https://docs.rs/tokio/1.53.0/tokio/task/fn.spawn_blocking.html),
  `abort()` may prevent a queued job from starting. Once the closure starts,
  neither abort nor timeout stops it. Arrange cooperative cancellation if possible
  and keep capacity charged until the work ends, for example by moving an owned
  permit into the closure.

## Detection patterns

| Symptom | Fix |
| --- | --- |
| Cleanup written after an `.await` on a cancellable path | Move it into a `Drop` guard |
| `select!` loop restarting `read_exact` or `read_to_end` when progress matters | Poll the same pinned future by reference, or track progress with cancel-safe reads |
| `std::sync::MutexGuard` alive across an `.await` | Release before awaiting, or use an async lock if it must span |
| `tokio::sync::Mutex` for a critical section with no await | Plain `std::sync::Mutex`; tokio's own docs prefer it |
| Spawn fails with "future cannot be sent between threads" | Find the non-`Send` value held across the await |
| Same code compiles under `spawn_local` but hangs | A blocking guard spans an await; the timeout cannot fire either |
| Blocking or CPU-bound call on the async path | Offload it; `spawn_blocking` under tokio, and note `block_in_place` is multi-thread only |
| Loop creating and awaiting each operation before starting the next, but overlap is intended | Poll concurrently or spawn with a bound; distinguish collecting already-spawned tasks |
| One spawned task per item of unbounded input | Bound the concurrency explicitly |
| CPU loop running more than about 100 µs without the task actually yielding — no await, or awaits that are always ready | Offload it, or yield every N items |
| Hot `async fn` taking a large argument by value | Process it in a plain `fn` returning `impl Future`, or pass a reference |
| Future size never measured on a hot path | `size_of_val` assertion in a test; Clippy `large_futures` |
| `let _ = spawn(...)` or a handle dropped immediately | Keep the handle to observe the outcome; check the runtime’s drop semantics |
| Timeout treated as proof a worker stopped | Retain and await the handle; do not release capacity on timeout alone |

## Review checklist

- For each await: if the future is dropped here, is any work lost?
- Does any select loop poll a non-cancel-safe operation?
- Does any guard that spans an await come from a std lock rather than an async one?
- Conversely, is an async mutex used where a short critical section never reaches an await?
- Is anything non-`Send` held across an await in a future that must be spawned across threads?
- Do sequential awaits delay starting work or just collect results in order?
- Is per-item concurrency bounded?
- Does any task run more than about 100 µs of CPU between actual yields, counting always-ready awaits as no yield?
- Is any hot future large, and is its size guarded by a test?
- Does every spawned task have an owner that observes its outcome?
- Does the code assume handle-drop detaches, on a runtime where it cancels?

## Anti-patterns

- A std lock guard held across an await: a compile error where `Send` is required, a hang where it is not.
- Blocking I/O on the runtime, diagnosed as a slow database.
- Starting the next operation only after the previous one finishes, while expecting overlap.
- A detached task whose panic nobody observes.
- Assuming a dropped task handle detaches, which inverts between tokio and smol.
- Reaching for an async mutex by default, where the guard never reaches an await.

## Sources

The 2026-11-05 additions were verified against:

- Alice Ryhl, "Async: What is blocking?" (10–100 µs between awaits).
- tokio: `task::yield_now`.
- Microsoft Pragmatic Rust Guidelines: M-YIELD-POINTS, M-ASYNC-STACK-SIZE.
- Clippy: `large_futures`, checked on a probe crate.
