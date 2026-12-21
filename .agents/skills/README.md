# Agent Skills

Consolidated agent skills for this workspace. Each skill is a directory holding a
`SKILL.md` entry point and optional companion files.

Skills are discovered by name and description, so a skill earns its place by being
findable at the moment it is needed and by owning its rules outright.

## Layout

```
<skill-name>/
  SKILL.md          entry point, required
  references/       lookup material read on demand
  prompts/          subagent templates
  scripts/          executables
  examples/         worked examples
```

`SKILL.md` frontmatter carries `name` (matching the directory) and `description`.
A description is third person and opens with its trigger, normally "Use when..."
and "Use before..." for a skill that runs ahead of the trigger rather than in
response to it. That opening is what routes work here, so it is load-bearing rather
than stylistic. Optional `uses:` records sibling skills the body names, with the
source repository each came from.

Authoring rules live in `writing-skills`. Adversarial testing lives in
`testing-skills`.

## What belongs here

This repository consolidates **cross-cutting craft knowledge**: rules that apply
across projects and stacks, and that several upstream sources each state slightly
differently. Consolidating them removes that redundancy and gives one consistent
voice, one home per rule, and one place to correct a mistake.

**Only reviewed, repository-owned skills are deployed.** External skills are
research inputs, not dependencies or automatic updates. For a necessary vendor
integration, maintain the narrow local procedure and refer to the applicable
version of the vendor's documentation. Don't mirror an entire changing API.

| Belongs here | Consult at the source |
| --- | --- |
| Accessibility, layout, typography, color, copy | Framework and library skills |
| Review, planning, debugging, testing workflow | Design-tool and IDE integrations |
| Repository conventions and process | CLI and API surfaces owned by their publisher |

## Parallel work

Use `dispatching-parallel-agents` to split independent investigations and
`subagent-driven-development` to execute an approved plan with subagents.
`orchestrating-parallel-delivery` owns recovery, shared verification and landing
when several independent results must become one release. It needs no particular
runner. Managed OMP delivery is optional; see `delivery/README.md` in the repository at the installed revision.

## One home per rule

Each rule lives in exactly one skill. Siblings name the owner rather than restating
it, because a rule stated twice drifts in one copy and goes stale in the other.
Where a concern crosses domains, the owning skill keeps the rule and the others
state only the hand-off.

Current UI ownership boundaries:

| Skill | Owns |
| --- | --- |
| `building-accessible-interfaces` | Semantics, keyboard, focus, forms, targets, motion constraints, whether contrast is required |
| `building-responsive-layouts` | Responsive adaptation, overlay stability, stacking order, safe areas, direction and locale resilience |
| `building-color-systems` | Ramp construction, color token tiers, notation and gamut, measuring rendered pairs, dark-mode palettes |
| `refining-typography` | Text rendering: scale, line-height, measure, wrapping, truncation, numerals, font faces |
| `writing-interface-copy` | User-facing wording: headlines, labels, errors, empty states, terminology, translation-safe strings, rhetorical devices as a budget, specifics true or absent |
| `designing-component-systems` | Component APIs, composition, state ownership, token consumption |
| `animating-interface-motion` | Whether to animate, continuity, entrance and exit shaping, technique choice |
| `following-repo-ui-conventions` | Repository convention precedence, theme safety, styling discipline |
| `designing-visual-direction` | Original visual concepts, references, focal points and composition when the existing style is not the answer |
| `improving-web-performance` | Loading, runtime responsiveness, visual stability, distinguishing empty and unavailable states |
| `visualizing-data` | Chart choice, aggregation, comparison populations and agreement between rendered values and alternatives |
| `reviewing-ux-in-browser` | Browser verification, including whether a restyle preserved actions and their results |
| `critiquing-visual-design` | Visual judgement: defect or taste, the evidence a finding carries, decoration doing no work, the main thing shown largest, emphasis, icon families |

How the UI skills compose. A solid arrow means "defers this concern to", declared in
the source skill's `uses:` block and stated in its hand-off line. The one dashed arrow
means "verifies", which is a procedure relationship rather than a deferral and carries
no `uses:` entry in either direction:

```mermaid
flowchart TD
  conv["following-repo-ui-conventions<br/>convention precedence"]
  a11y["building-accessible-interfaces<br/>semantics, keyboard, focus"]
  layout["building-responsive-layouts<br/>adaptation, direction"]
  type["refining-typography<br/>text rendering"]
  color["building-color-systems<br/>palette construction"]
  copy["writing-interface-copy<br/>wording"]
  comp["designing-component-systems<br/>component APIs"]
  perf["improving-web-performance<br/>loading, runtime"]
  motion["animating-interface-motion<br/>motion craft"]
  browser["reviewing-ux-in-browser<br/>verification"]
  critique["critiquing-visual-design<br/>visual judgement"]

  direction["designing-visual-direction<br/>original concepts"]
  conv --> a11y & layout & type & color & copy & critique & direction
  direction --> comp & critique
  critique --> comp & color & a11y & type & copy & layout & motion & perf & browser & direction
  a11y --> color & type & copy & layout & motion
  layout --> type & a11y & perf
  type --> a11y & color & copy & perf & layout
  color --> a11y & comp & type
  copy --> type & a11y
  comp --> color & type
  motion --> a11y
  perf --> layout
  data["visualizing-data<br/>quantitative comparisons"] --> a11y

  terminal["verifying-terminal-interfaces<br/>terminal QA"]
  browser --> a11y & terminal
  browser -.->|verifies| conv
```

`following-repo-ui-conventions` is the entry point and takes no inbound deferral on
purpose: it sets the local style, not exceptions to usability or accessibility.
`reviewing-ux-in-browser` verifies the others, so its verification arrow is dashed;
the solid arrow into it hands over the capture of rendered
states, not a rule. `critiquing-visual-design` is a judgement rather than a layer: it
decides whether what a reviewer sees is a defect or taste and what evidence a finding
carries, then hands each defect's rule to the layer that owns it. That is why it points
at nearly every UI skill and owns only the composition questions none of them covers.

Rust ownership boundaries:

| Skill | Owns |
| --- | --- |
| `writing-idiomatic-rust` | Ownership at API boundaries, `Rc`/`Arc`, clones, integer overflow and casts, iterators, dispatch |
| `handling-rust-errors` | Panic versus `Option` versus `Result`, assertion messages, `catch_unwind`, poisoned locks, error-type design |
| `designing-rust-apis` | Public surface: newtypes, naming, traits, `#[non_exhaustive]`, `#[must_use]`, features, builders, I/O at the edges, re-exports, docs, macros |
| `optimizing-rust-hot-paths` | Runtime cost: measurement, allocation, footprint, indirection, hashing, batching, buffered I/O, release-profile settings |
| `configuring-rust-lints` | `[lints]` tables, Clippy groups and restriction picks, `#[expect]` versus `#[allow]`, confining `unsafe`, lint and format CI |
| `reviewing-unsafe-rust` | What each unsafe operation requires, `SAFETY` arguments, safe-abstraction contracts, FFI boundaries |
| `writing-async-rust` | Cancellation, state across await points, future size, blocking and yield budget, task lifetime |
| `hardening-rust-supply-chain` | Dependency policy, lockfile discipline, advisory response |
| `speeding-up-rust-builds` | Compile time: crate graph, dev profiles, linking |

```mermaid
flowchart TD
  idio["writing-idiomatic-rust<br/>ownership, dispatch"]
  errors["handling-rust-errors<br/>panics, error types"]
  api["designing-rust-apis<br/>public surface"]
  perf["optimizing-rust-hot-paths<br/>runtime cost"]
  lints["configuring-rust-lints<br/>lint policy"]
  unsafe_["reviewing-unsafe-rust<br/>soundness, FFI"]
  async_["writing-async-rust<br/>cancellation, await points"]
  supply["hardening-rust-supply-chain<br/>dependency policy"]
  builds["speeding-up-rust-builds<br/>compile time"]

  idio --> errors & api & perf & lints & unsafe_ & async_ & builds
  errors --> idio & api & unsafe_
  api --> idio & errors & perf & lints
  perf --> idio & errors & unsafe_ & async_ & builds
  lints --> idio & errors & api & unsafe_ & supply
  unsafe_ --> idio & errors & lints & supply
  async_ --> idio & errors
  supply --> unsafe_
  builds --> idio & perf
```

`writing-idiomatic-rust` is the entry point for Rust work, and routes each concern to
its owner. The split between it and `reviewing-unsafe-rust` is what the compiler
checks: ownership questions the borrow checker settles belong to the first, and
obligations it cannot see belong to the second. `writing-async-rust` splits on the
same principle — a future dropped at an await point is a hazard no type in the
signature reports. `configuring-rust-lints` owns no coding rule of its own. It owns
the mechanism that enforces the other skills' rules, and each rule stays with the
skill that states it. `designing-rust-apis` also defers to `evolving-shared-contracts`
for rolling a breaking change out across consumers.

Design and domain ownership boundaries:

| Skill | Owns |
| --- | --- |
| `modelling-domains-and-events` | Ubiquitous language, bounded contexts as modules, aggregates, event ownership, outbox, process managers |
| `modelling-domain-invariants` | What the store enforces inside one module: constraints, keys, defaults, nullability |
| `designing-idempotent-boundaries` | Handlers invoked more than once: keys, dedupe, replay safety |
| `evolving-shared-contracts` | Changing a shape more than one party depends on |
| `weighing-quality-dimensions` | The 26 quality dimensions: what a decision moves, the reviewer's sweep, gates for measurable claims |
| `challenging-assumptions` | One second opinion on a decision: what could reverse it, inline or with a fresh reader |
| `mapping-complex-decisions` | Dependencies, owners and unresolved choices across sessions, before an implementation plan is ready |
| `running-design-salons` | Exploring an open design with several agent sessions: lenses, rounds, the fresh adversary, recording as proposed |
| `reviewing-a-design-corpus` | Reviewing design documents rather than code: a context-free restatement, numbers first, consistency, drift from the code |

```mermaid
flowchart TD
  domains["modelling-domains-and-events<br/>contexts, aggregates, events"]
  inv["modelling-domain-invariants<br/>store-enforced rules"]
  idem["designing-idempotent-boundaries<br/>replay safety"]
  contracts["evolving-shared-contracts<br/>shared shapes"]
  quality["weighing-quality-dimensions<br/>the -ilities sweep"]
  brain["brainstorming"]
  plans["writing-plans"]
  reviews["requesting-code-review<br/>receiving-code-review<br/>reviewing-a-design-corpus"]
  salon["running-design-salons<br/>multi-session exploration"]
  challenge["challenging-assumptions<br/>one decision"]

  domains --> inv & idem & contracts
  inv & idem & contracts --> domains
  contracts --> inv
  mapping["mapping-complex-decisions<br/>unresolved choices"]
  handoff["handing-off-work"]
  brain --> domains & plans & mapping
  mapping --> handoff & plans
  handoff --> mapping
  plans --> quality & brain & mapping
  reviews --> quality
  quality --> plans & idem
  salon --> reviews & quality & brain
  brain & plans & salon --> challenge
```

`modelling-domains-and-events` runs before code and decides where a concept lives;
`modelling-domain-invariants` then decides what the store enforces inside that
module. `weighing-quality-dimensions` is a sweep rather than a domain: planning and
review skills defer the dimension check to it, and it owns no rule they restate.
`running-design-salons` explores before any of them judges: its output is proposed
until a review and the owner settle it, so it defers verification to the review
skills and shaping with the owner to `brainstorming`.

For factual questions that depend on source scope, release identity or
corroboration, use `researching-with-evidence`. It owns the difference between
an unsupported inference and a documented fact. `systematic-debugging` owns
local failure diagnosis; `verifying-before-completion` owns completion claims.

When choosing a test boundary, use `test-driven-development`. Its testing
references cover what a double can establish, durable outcomes and observed
contention. `testing-skills` evaluates the agent's behavior, not the application.

## Customer, search and editorial work

| Skill | Decision it owns |
| --- | --- |
| `researching-customers` | Who to interview, what to ask and what the sample supports. |
| `positioning-products` | Who has a reason to switch, from what, and which claims can be sustained across pages. |
| `auditing-search-visibility` | Why pages aren't found, which URLs should be indexed and how to check a move. `improving-web-performance` keeps basic metadata and loading checks. |
| `optimizing-conversions` | Where visitors drop out after arrival and whether an intervention improves the intended outcome. |
| `writing-interface-copy` | Words in the product and on its landing pages once the offer is clear. |
| `editing-prose` | Revising existing correspondence, articles and technical prose without changing the account or the writer's voice. |

These are separate tasks. A question about customer evidence doesn't commission a campaign. A search diagnosis doesn't authorize connecting an account or publishing redirects.

## Upstream tracking

`provenance.json` separates derivation (`upstreams`, per-skill `upstream` and
`references`) from later inspections (`reviews`). Never advance a fork pin just
because a source was checked. For a GitHub review record the exact commit, the
paths or evidence examined, license information, disposition and rationale. A
review covers **only** its stated scope, not every file at that commit. A missing
or ambiguous license is not permission to copy. The living-document records
identify the claims checked; revisit these manually when the technology changes.
Each owned file has a SHA-256 of its current bytes. Where available, upstream
status distinguishes `identical`, `diverged`, `added-locally`, `rewritten` and `native`.

Upstream bytes are not vendored into this repository. They are fetched on demand at
the pinned commit, and the recorded hash verifies what comes back, so a drift check
does not have to trust the network.

This exists so an upstream can be re-merged deliberately and periodically. Re-merge
means fetching the current upstream, diffing it against the pinned commit, reading
what changed, and deciding. It is not an overwrite. A skill marked `rewritten` was
rebuilt in this repository's voice, so upstream changes are input to judgement rather
than a patch to apply.

The tradeoff is deliberate: a re-merge needs network access, and an upstream that
force-pushes or disappears takes its history with it. The pins are public
repositories and the recorded hashes still prove drift, so the bytes were not worth
the megabyte they cost.

Skills marked `owned: false` are absent from this tree by decision, and the record
says which decision: left to its publisher, merged into a sibling, or retired. The
entry survives so a later pass finds the reasoning instead of re-adopting the skill.

## Check and stage a release

From a trusted checkout, using Bun 1.4.4 and Git:

```sh
bun .github/scripts/skills.ts check
bun test ./.github/scripts/skills.test.ts
bun .github/scripts/skills.ts watch
```

`check` is offline. It enforces ownership, file hashes, source records, skill
metadata, declared handoffs and ordinary relative Markdown links. `watch` uses
an authenticated `gh` to report GitHub default-branch changes. A missing result
is an error, not an unchanged source. The scheduled job runs weekly. Triage
changes monthly, revisit discovery quarterly and review major releases or
observed failures immediately. Review diffs against the last inspected scope;
for newly selected paths start from the original pin or inspect them in full.
Neither command writes the catalog. These checks don't establish that a skill
works; use the behavioral evaluation procedure too.

For a release, set `approved_commit` to the owner-approved full local commit ID
and `new_profile` to a **nonexistent**, private destination outside the active
profile. Only use a commit containing the reviewed manifest and validation rules.

```sh
bun .github/scripts/skills.ts compare "${approved_commit:?}" "${HOME:?}/.agents"
bun .github/scripts/skills.ts stage "${approved_commit:?}" "${new_profile:?}"
bun .github/scripts/skills.ts compare "$approved_commit" "$new_profile"
```

`compare` reports differences from the selected revision (1 for drift, 2 for
errors). Differences can be either local edits or release changes. Compare with
the previously deployed revision too, and reconcile unknown files or edits before
switching. Legacy locks without a commit pin report drift. `stage` reads committed
Git blobs only, writes `skills/` and a new v3 `.skill-lock.json` and checks them.
Only skill directories ship, not this catalog README. File records default to
non-executable; scripts requiring execute permission declare `executable: true`.
Never activate a partial or failed stage. Retry in a fresh directory; no command
switches a running session or deletes an existing destination.

Test discovery with a fresh isolated home pointing to the new `.agents` profile.
For a manual cutover, stop writers, back up **both** current entries together,
retain unrelated profile contents and preferences, then put both staged entries
in their place and compare again. Restore both backups on failure. If the host
uses a separate lock location such as `XDG_STATE_HOME/skills`, resolve that
before switching. Never run a vendor sync over an owned installation.

## Compare routing across releases

[The fixed panel](../../.github/skill-routes/) contains synthetic requests, stable IDs and expected sets of skill names. Keep a positive request per skill, near misses, unrelated requests (`[]`) and explicit multi-part work. Keep unseen transfer cases separate. CI runs the offline coverage check and grader tests, **not inference**.

```sh
route() { bun .github/scripts/skills-routing.ts "$@"; }
route check
run=$(mktemp -d)
route prepare "${old_profile:?}/skills" > "$run/old-prompts.json"
route prepare > "$run/new-prompts.json"
```

Send each string in `prompts` alone to a fresh, tool-free session under matched settings. Don't send the answer key, load other skills or fill in missing replies. Save each trial's returned arrays as an array of batches. Supply the resolved `model` and the same `settings` label for matching runner versions, budgets and options.

A batch shares context. Check close calls again as single requests. `score` grades only the batch. Retain each single-request probe with its release comparison. If the **candidate** misses one, record that miss and hold the release even if `score` exits 0. Don't overwrite observations to make them agree.

```sh
for label in old new; do
  jq --arg model "${model:?}" --arg settings "${settings:?}" --slurpfile replies "$run/$label-responses.json" \
    '{suite,catalog,model:$model,settings:$settings,answers:($replies[0] | add)}' "$run/$label-prompts.json" > "$run/$label.json"
done
route score "$run/new.json" "$run/old.json" > "$run/comparison.json"
```

Retain the files, revisions, date and comparison privately under a fresh run ID, including failed trials. The hashes identify the panel/protocol and visible names and descriptions, not skill bodies or the model that produced the replies. `score` checks the candidate hash against this checkout and regrades both runs. Verify the supplied prior hash against the intended release yourself. `sameCatalog: true` compares identical triggers, useful for repeatability but not for crediting a routing improvement.

Exit 1 means a wrong route, even when the overall score rose. Exit 2 means invalid or incomplete evidence. Re-run both catalogs on the same panel after a case changes. Use `testing-skills` for matched repeats, uncertainty and execution tests; a correct selection doesn't prove that the skill works.

## Adding or changing a skill

1. Check whether an existing skill already owns the rule. Extending beats adding.
2. Read `writing-skills` before authoring, and follow the calibration and
   detection-table conventions there.
3. Keep the body tight. Long reference material belongs in `references/` — the
   pointer must move with it; see `writing-skills/references/corpus-defect-patterns.md`.
4. Never assume a sibling skill is installed. Imperative hand-offs need a fallback.
5. Record provenance for anything derived from an upstream source.
6. Add a realistic routing case for a new skill and preserve cases for its nearest neighbors.
