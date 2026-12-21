# Delivery benchmarks, phases A–G

[How OMP runs a change](README.md) · [Interruption trials](recovery-trials.md)

**December 19–20, 2026.** Native OMP ran 30 overlapping writers on one Linux laptop. That’s not a safe default for every workload.

| Question | Finding |
| --- | --- |
| Does adding writers help? | In C, 16 and 30 writers finished in nearly the same total time once remote checks were included. |
| Was OMP faster than Relay? | In F, the first workflow won both times. The six-slot runs used 12 writers, not 30. |
| Were passing feature tests enough? | In G, both workflows broke the same existing API. Review the combined revision. |

The experiments used OMP 19.8.4, Git and disposable checkouts on ZFS. The shared user cgroup had a 9 GiB memory ceiling and no explicit CPU quota. Process RSS, proportional resident memory (PSS) and cgroup usage measure different things. Cgroup samples include other processes and cache; mount usage includes unrelated writes. Background load, provider latency and remote check time varied. Unless repetitions are stated, each configuration ran once.

## A–B: what fits on the laptop? (19 December)

**A — isolation.** OMP's native isolation lifecycle, three trials per configuration. The fixture had 1,028 tracked files in 64 directories, 8 MiB of random binary data, staged and unstaged edits, an untracked binary and an ignored generated file. Medians in milliseconds; ready includes creation and baseline capture.

| Destination and selection | Ready | Capture patch | Cleanup |
|---|---:|---:|---:|
| Cross-dataset, auto → `rcopy` | 495 | 98 | 190 |
| Cross-dataset, forced `rcopy` | 544 | 99 | 190 |
| Same dataset, auto → reflink | 594 | 92 | 183 |
| Same dataset, forced reflink | 669 | 88 | 191 |

Cross-dataset reflinking failed. Both backends preserved local edits and untracked input, captured binary changes and deletions, and left the parent unchanged. Only reflink included ignored content, which can include local configuration. Auto and forced selection within a pair exercised the same backend. A separate G probe on 645 files measured **open plus cleanup** at 151 ms auto versus 149 ms forced reflink (five warm trials each). Neither fixture predicts full-checkout time or demonstrates a need for a custom ZFS backend.

**B1 — dispatch.** A loopback provider held one request per native `task` child at a barrier. At 1/8/16/30/32 children, time to all active was 0.126/0.798/3.49/6.37/5.72 s; active OMP PSS including the parent was 194.0/227.6/341.4/448.3/470.8 MiB. All 87 distinct replies arrived. This measured runtime overhead, not inference.

**B1.5 — editing.** In one persistent RPC session, two waves of 32 isolated writers each read three files and made two edits on a 48-file TypeScript fixture. With scripted responses and automatic diagnostics off, all 64 patches validated; peak OMP plus daemon PSS was 998.5 MiB. The three-second idle timeout disposed of sessions but left 64 workspaces until parent shutdown. In a separate two-wave **two-writer** comparison, post-idle PSS after wave two including TypeScript processes was 312.3 MiB without diagnostics, 1,867.5 MiB with private language servers and 1,861.5 MiB with a shared broker. No 32-writer language-server trial ran.

**Live pilot.** Thirty model-backed TypeScript outputs on a reduced Tickify fixture passed real and edge inputs at each cap (8/16/30: 129.96/110.36/100.49 s). The first full checkout at cap 8 hit the 360 s cutoff with **16/30** patches amid competing work; the limiting resource was not isolated. Concurrent cloning also exposed a disappearing Git index lock; [423ec9f](https://github.com/audacioustux/agents/commit/423ec9f2f507d5e4a0ff42aef4f2e4be54eccaf9) disabled optional locks during admission. The later C runs followed background-load cleanup; they do not isolate the fix's effect.

## C–D: full Tickify checkout (20 December)

**Recovery controls.** An earlier loopback experiment also called C recovered partial edits after process kills and a captured patch before acknowledgement. Reopening the conversation did not restart the isolated writer. In the live three-writer pilot, an injected bad timing entry failed one of 15 remote tests and earned no receipt. Rejecting dependents first and rebuilding from the same two good patches passed all 15 plus CLI checks over 120 units. An invalid receipt failed. A kill after a write preserved partial work; neither incomplete promotion nor duplicate dispatch was allowed.

**C — writer scaling.** Same 30 independent timing-report modules, 10,323 tracked entries, Copilot GPT-6.3 Astra. Actual overlap reached each cap. The attempted `rcopy` override used the wrong settings key, so **all used auto**. Seconds, including planning, worker execution, assembly and revision-bound remote checks:

| Cap | Plan | Workers | Assemble | Remote | Total | Verified/min | Peak cgroup MiB | Mean CPU cores |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 27.50 | 201.48 | 2.47 | 73.57 | 305.02 | 5.90 | 4,481 | 1.76 |
| 16 | 27.37 | 163.37 | 2.38 | 34.06 | 227.18 | 7.92 | 3,456 | 2.43 |
| 30 | 26.34 | 137.22 | 2.50 | 58.61 | 224.67 | 8.01 | 3,853 | 2.91 |

Each combined tree passed 30 real-table cases, 30 edge cases and 15 regression tests. No high-memory or OOM events. Every session retained up to 30 workspaces. Median dispatch-to-ready rose from 10.0 to 25.9 to 51.1 s. Remote variability nearly erased the worker-time gain from 16 to 30.

**D — mixed work.** Same eight timing helpers, four source lookups and four review proposals (two faulty). All six configurations scored 16/16. Execution includes planning; total adds assembly and remote checks.

| Configuration | Execution s | Remote s | Total s | Peak workspaces |
|---|---:|---:|---:|---:|
| Auto, cap 8 | 86.57 | 81.37 | 168.60 | 16 |
| `rcopy`, cap 8 | 75.00 | 41.61 | 116.98 | 16 |
| Auto, two sessions of 8 | 85.43 | 35.78 | 121.56 | 8 |
| Auto, cap 16 | 58.95 | 36.93 | 96.18 | 16 |
| Pinned Copilot, 16 | 61.39 | 51.02 | 112.71 | 16 |
| Pinned OmniRoute, 16 | 68.35 | 44.90 | 113.61 | 16 |

At cap 8, auto had faster median readiness than `rcopy` (5.07 vs 8.08 s) despite slower overall execution. All 16 Git removals needed fallback cleanup; none remained. Alternating Git status probes measured 69 ms uncached vs 24 ms with the untracked cache; both detected a new file. An offline OmniRoute attempt actually used Copilot for all 16 and was excluded. Online allowlisted runs verified the recorded low-effort selectors (Copilot Astra vs OmniRoute `auto/best-coding`), not the gateway's underlying model or comparable token costs.

## E–F: fixed waves versus rolling dispatch (20 December)

Matched queue runs used the same starting revision and 30 short assignment bodies per comparison, six slots, Sonnet 5.5 medium for 12 writers, Sonnet 5.5 low for nine lookups and Fable 5.2 high for nine review cases. Reviews graded supplied proposals, not the writers' patches. Relay queued sandboxed Claude Code jobs with account selection and quota refresh; its OMP adapter lacked OmniRoute quota telemetry. Native OMP used OmniRoute. Credentials, harness prompts, context, packaging, caches and load differed. These are workflow timings, not an isolated scheduler comparison.

**E — bounded waves.** A separate native run completed 16/7/7, scoring 30/30. Load stopped admission after 16; resubmission ran only the remaining 14. Peak cgroup usage was 5,109 MiB. Killing the launcher in a recovery probe blocked a second owner until teardown; both completed results reconciled without redispatch.

In the six-slot comparison, Relay ran a 19.1 s pilot then 29 jobs in 79.6 s: **98.7 s active, 178.5 s including the operator gap**. Native took **245.3 s** in five waves, about 106 s within child spans and 139 s outside them. Assembly plus remote checks added 33.0/31.8 s respectively, excluding branch collection and manual review. Both passed 12 writer checks, 15 regressions and nine verdicts. Lookups were 9/9 vs 8/9 (duration instead of unit name). Relay recovered two rate-limited reviews.

**F — one SDK parent, rolling admission.** No split pilot. Wall time from launcher through completion excludes collection, replay, integration and remote checks. Two pairs reversed order:

| Pair | Order | Workflow | Seconds | Writers | Exact lookups | Verdicts | Original strict score |
|---|---:|---|---:|---:|---:|---:|---:|
| 1 | 1 | Relay | 108.58 | 12/12 | 9/9 | 9/9 | 30/30 |
| 1 | 2 | Native | 169.70 | 12/12 | 8/9 | 9/9 | 26/30 |
| 2 | 1 | Native | 116.55 | 12/12 | 8/9 | 9/9 | 26/30 |
| 2 | 2 | Relay | 121.92 | 12/12 | 8/9 | 9/9 | 29/30 |

The strict grader stripped a Relay-only final report and rejected three verbose but correct native reviews per run. Symmetric first-paragraph scoring found every verdict correct. One ambiguous lookup elicited both name and duration from native and only duration once from Relay. After conflicting report instructions were removed, a separate native report-only run scored 18/18 strictly; it does not replace these timings.

All four trees passed remote bundling, behavior checks and 15 regressions. Native replay dispatched zero. The first six conversations finished before the seventh began in both native runs; later groups overlapped. Load samples imply a ceiling below six for about 35/45 s. Relay recovered three real rate-limited attempts; native short-reset retry and long cooldown were tested with controlled HTTP 429s, not equivalent account rotation. No OOMs. The first workflow won each pair. The results cannot separate order effects, rolling admission and removal of coordinator overhead.

## G: review the combined change (20 December)

One pair, Relay first, same historical base, four slots, identical Sonnet 5.5 medium assignments editing existing implementations and tests: event deadlines, streaming CSV, escaped template braces and retry budgets. First-pass worker time excluded collection, checks, review and correction.

| Workflow | Seconds | Feature checks | Combined behavior | Package types | Callback compatibility |
|---|---:|---:|---|---|---|
| Relay | 47.8 | 4/4 | Pass | Fail | Fail |
| Native | 66.2 | 4/4 | Pass | Pass | Fail |

Independent Fable reviews caught the same regression in both: `[[1, 2]].map(csvLine)` produced `["102"]` instead of `["1,2"]` because the row index became the delimiter. Relay also widened a literal in a test. After reproducing the failures, one correction round replaced two Relay assignments and one native assignment. Both rebuilt trees passed callback and combined behavior checks, all five TypeScript projects and package tests (130 Relay, 125 native). Fresh review found a **remaining native regression**: a sparse CSV row hole became `undefined` text. Reproduced; stopped at the correction limit. Neither candidate was published. A separate then-current-main probe covered only two read-only answers and zero redispatches.

## Evidence and reproducibility

This reconstruction uses archived experiment reports for A–B and the pilots, retained C–G metrics, grades and check records, and [PR #104](https://github.com/audacioustux/agents/pull/104). Public implementation landmarks: [bounded waves](https://github.com/audacioustux/agents/commit/f834fe6dcfd997a4a475b567e610688c0669031c), [rolling SDK](https://github.com/audacioustux/agents/commit/4e268f2e9adc96b54f37034fbcf8aa7fb075177c), [supervised delivery](https://github.com/audacioustux/agents/commit/d289f6ea8ee96570cc7a76751c6dbd15df7d4dbd). These are **not all timed revisions**. F used a runner snapshot (SHA-256, not a Git ID) `ec81c6526534ceaec2f1ff6c14d8748bd5ff536e888085e39ad409569d85036a` before review hardening. G preceded Opus-driven startup reservation and refusal-diagnostic fixes. Neither final revision was retimed here.

Do not extrapolate B1.5 language-server costs linearly or assume the same diagnostics settings throughout C–G. Measure editor services, project size and actual writer overlap together before sizing a host. Final G checks were separate: 37 focused tests, 173 assertions and strict TypeScript passed; a three-role smoke run captured three jobs and its replay dispatched none. This was not a repeat of the matched benchmark.

The private source revisions, exact briefs, graders, raw samples and worker transcripts are not a public replay kit. Early fixture scripts and exact timed commits are not established for every phase. To compare a new revision, freeze the source, runner, assignments, grader and remote environment; record actual routes, effort, load, retries and peak overlap; reverse order and repeat. Separate dispatch, collection, checks and correction. None of these trials measured a full application build, sustained production capacity, billing parity or unattended safety.
