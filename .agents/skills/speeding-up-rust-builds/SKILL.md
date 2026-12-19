---
name: speeding-up-rust-builds
description: Use when a Rust project's compile times are slowing the edit-test loop — measuring where the time goes, splitting crates, and tuning dev profiles without touching release output.
uses:
  - name: writing-idiomatic-rust
    source: audacioustux/agents
  - name: optimizing-rust-hot-paths
    source: audacioustux/agents
---

# Speeding Up Rust Builds

## Overview

Rust build time is dominated by a few structural properties of the crate graph, not
by the amount of code. A project can shed a large fraction of its incremental
rebuild time without deleting a line.

The rule that governs everything here: dev builds and release builds have different
jobs, and most of what makes a release build good makes a dev build slow.

## When to use

Use for:

- an edit-test loop that has become slow enough to change how people work
- CI build times
- deciding what belongs in its own crate

Runtime performance belongs to `optimizing-rust-hot-paths`; this skill is about
compile time only. Code shape questions belong to `writing-idiomatic-rust`.

## Measure first

Ask the compiler where the time went before changing anything. `cargo build --timings`
writes an HTML report to `target/cargo-timings/` showing per-unit durations, which
units each completion unblocked, and concurrency over time.

That timeline is the thing worth reading. Total time is much less informative than
the critical path, because crates compile in parallel and only the chain that
serialises actually costs wall-clock time. Shaving a crate that was already running
alongside something slower changes nothing.

Distinguish a clean build from an incremental one. They have different bottlenecks,
and the incremental case is the one developers feel.

## The crate graph

A single crate compiles as one unit. Splitting a large one into several lets Cargo
compile them in parallel and lets an edit invalidate only part of the tree.

Three splitting rules, in order of payoff:

Split along the direction code actually depends. Cargo rejects a cycle between
packages outright — `error: cyclic package dependency`, at resolution, before
anything compiles — so a mutually-referencing module pair cannot simply be cut in
two. Untangling that coupling is the work the split depends on, not an optimisation
to do afterwards. The one legal cycle is through `dev-dependencies`, and it costs
ordering: under `cargo test` the dependency must build before the crate that tests
with it.

Give procedural macros their own crate. Cargo pipelines `rlib` dependencies — a
dependent can start once its dependency finishes metadata, before codegen — but a
proc-macro is a linkable output, so it is excluded from pipelining in both directions.
Everything depending on it waits for a full build, and a proc-macro sharing a crate
with ordinary code drags that code onto the critical path of every dependent.

Isolate code that changes often. Invalidation propagates downstream, so a
frequently-edited module sitting in a foundational crate rebuilds the world on every
save. Moving it to a leaf costs nothing and stops the cascade.

## Debug info and LTO

Debug information is usually the largest single dev-profile cost, and the dev default
is full info. `debug = "line-tables-only"` is the cheapest setting that still gives
backtraces with file and line.

Same 33-binary relink:

| `debug` | Time | Resolved frames |
| --- | --- | --- |
| `true` | 29.2s | 41 |
| `"line-tables-only"` | 10.1s | 41 |
| `0` | 6.6s | 0 |

In that run, the first two settings resolved the same number of frames. The
tradeoff is losing variable inspection in a debugger, not a fixed speedup.

That makes the tradeoff a per-session one rather than a project-wide loss:
`CARGO_PROFILE_DEV_DEBUG=true cargo build` restores full info for a `gdb` or `lldb`
session. `[profile.bench]` inherits `release` by default. Set its debug info for
the profiler you use: [line tables](https://doc.rust-lang.org/cargo/reference/profiles.html#debug)
suffice for file and line attribution; full variable information is a separate need.

`debug = 1` (`"limited"`) is a middle option — it adds module-level info but drops
type and variable info — so it is not the cheapest, and claiming otherwise misreads
the ladder. The string forms need Rust 1.71 or newer; the numeric and boolean forms
work on older toolchains.

[Cargo’s `lto = false`](https://doc.rust-lang.org/cargo/reference/profiles.html#lto)
allows thin-local LTO within one crate only when optimisation is on and there is
more than one codegen unit. That includes the default release profile, not default
dev (`opt-level = 0`). Changing dev to `lto = "off"` saves no LTO work there.

## Linking

Inspect the actual slow target, not a standalone `rustc` probe. For example,
`cargo rustc -p server --bin server -- --print link-args` selects one binary.
For an integration test, use `--test upload --profile test` instead of `--bin server`.
Match the build’s features, profile and target triple. This [builds and links](https://doc.rust-lang.org/rustc/command-line-arguments/print-options.html#link-args);
it is not a metadata query. If Cargo considers the unit fresh, silence isn't
linker evidence. Inspect a saved link invocation or, if a rebuild is warranted,
use a fresh target directory; don't clean a shared cache. `cc` names a driver,
not the linker it launches.
Look for `-fuse-ld` and driver search paths. On ELF, `Linker: LLD` in the
[output’s `.comment` section](https://lld.llvm.org/#using-lld) can confirm lld.

Rust 1.90 made lld the default on `x86_64-unknown-linux-gnu`. Check the actual
compiler distribution and driver: [rustc can fall back](https://doc.rust-lang.org/rustc/codegen-options/index.html#linker-features)
if the driver rejects the flag. The stable opt-out there is `-Clinker-features=-lld`.
The explicit `+lld` opt-in is unstable. That does **not** mean an installed lld
requires nightly: on targets with a compatible [GCC driver](https://gcc.gnu.org/onlinedocs/gcc/Link-Options.html),
try `-Clink-arg=-fuse-ld=lld` on the selected link.

When Cargo links many binaries concurrently, each ELF lld invocation can use
all available hardware threads. Compare the same relink with and without a cap;
a single large link may benefit from parallelism.

Relinking 33 test binaries on a 12-core box after a one-line change:

| Linker | Time |
| --- | --- |
| GNU bfd | 38.3s |
| lld, `--threads=1` | 13.1s |
| lld, default threads | 120-150s |

Here, passing `-Clink-arg=-Wl,--threads=1` through the C driver left parallelism
to Cargo. Keep it only if measured, and only on links using a linker that accepts it.

## Optimising dependencies

Optimising dependencies while leaving your own crate unoptimised is a real lever:
`[profile.dev.package."*"]` applies to every non-workspace dependency. Prefer
`opt-level = 1` over 2 or 3 — at 2 and above a crate stops sharing monomorphised
generics across crate boundaries, which can cost more than the optimisation gains on
generic-heavy trees.

## Codegen backend

An alternative codegen backend such as Cranelift can compile substantially faster at
the cost of slower generated code, which is the right trade for dev and wrong for
release. It is nightly-only: `codegen-backend` is an unstable Cargo feature and
requires opting in explicitly, so it is not available to a project on stable.

## Guarding the result

Compile time regresses the same way any other budget does — gradually, through changes
that each seem small. A dependency added for one function, a proc-macro pulled into a
foundational crate, a generic instantiated across many types.

If build time matters enough to fix, it matters enough to measure again later. The
timing data the compiler already emits is enough; the point is looking at it on a
schedule rather than once.

## Detection patterns

| Symptom | Fix |
| --- | --- |
| A crate was sped up and total build time did not move | It was never on the critical path; read `--timings` |
| Split plan blocked by a mutual reference | Untangle the direction first; Cargo rejects package cycles outright |
| Proc-macro sharing a crate with ordinary code | Give it its own crate; it cannot be pipelined |
| A frequently-edited module in a foundational crate | Move it to a leaf; invalidation flows downstream |
| Dev relinks are slow and only file and line are needed | Compare `line-tables-only` with full debug info |
| Profiler cannot attribute samples to source lines | Check the debug info in the profile actually measured |
| `lto` enabled in dev | Turn it off; it optimises runtime nobody is measuring mid-loop |
| Many concurrent lld links got slower | Measure with a thread cap on those links |
| `.cargo/config.toml` sets a linker nobody confirmed is in use | Inspect the affected Cargo target’s link arguments, not just the driver name |
| `opt-level = 3` on dependencies in dev | Use `1`; 2+ stops sharing monomorphised generics across crates |
| Cranelift configured on a stable toolchain | It is nightly-only |

## Review checklist

- Has the build been timed with `--timings`, and the critical path read rather than the total?
- Are clean and incremental builds distinguished?
- Is the intended split along a one-way dependency, or does the code still reference back?
- Do proc-macros live in their own crate, given they cannot be pipelined?
- Is dev debug info reduced, and LTO left off?
- Has `--print link-args` confirmed which linker actually runs, per target rather than per toolchain?
- If concurrent links oversubscribe the machine, has a thread cap been measured?
- Does the measured profile include the debug info the profiler needs?
- If dependencies are optimised in dev, is `opt-level = 1` used rather than 2 or 3?

## Anti-patterns

- Optimising a crate that was never on the critical path.
- Planning a split across a mutually-referencing module pair, which Cargo will reject.
- Full debug info where line tables would do.
- Sending lld-specific flags to every linker in a mixed fleet.
- Assuming the linker default is toolchain-wide.
- Assuming Cranelift is available on stable.
