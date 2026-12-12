# fleet

The laptop's side of running coding work as Claude project threads, across accounts and repos.
It replaces relay ([the plan](https://claude.ai/artifact/LNiHtzA3fpaE8wPHfxaj2s)).

Work happens in the cloud: each issue is a thread in a Claude project with the repo attached. The
thread pushes a `claude/<issue>` branch and opens a pull request; the PR check gates it; the lead
reviews and puts it in the train, which gates the batch and moves main. `fleet` does the mechanics
around that, and no thinking:

| Command | What it does |
|---|---|
| `fleet check` | Every problem in `fleet.toml`, all at once. Every other command refuses a config with problems. |
| `fleet status` | Each project's jobs against its cap, and each account's fullest meter. |
| `fleet quota [--refresh]` | Each account's meters from `claude -p /usage`, cached for `quota.cache_secs`. |
| `fleet job new <id> --project <p> --issue <n> [--kind <k>]` | A planned job. |
| `fleet job move <id> <event> [--pr <n>]` | Moves a job through its state machine (below); a move out of order is refused. |
| `fleet dispatch <id> [--record]` | Picks the manager project furthest under its pace within the caps, keeping an issue on the account that has its context, or says why the job waits (exit 3). |
| `fleet gated <project> <commit>` | The train records the commit it gated and pushed. |
| `fleet watch-main` | Main's tip against the last gated commit; a foreign tip runs `alarm.command` once and exits 2. |
| `fleet setup [--out ~/fleet] [--socat-dir <dir>] [--dry-run]` | Writes each bridge's sandbox settings and systemd user unit, and lists what is new or changed. It never starts, stops or enables a service. |
| `fleet digest` | The daily digest, one line per project and one for quota. |
| `fleet doctor [--socat-dir <dir>]` | Accounts signed in, checkouts, state folder, socat and bubblewrap, units installed and current. |

## A job's states

```
planned -dispatch-> dispatched -started-> working -pr-opened-> pr_open
pr_open -check-passed-> green -approved-> queued -landed-> landed
pr_open/check_red -check-failed-> check_red (round n), failed after 3 rounds
green/queued -sent-back-> working
any non-final -fail:<reason>-> failed, -cancel-> cancelled
```

Only `dispatched`, `working`, `pr_open` and `check_red` hold a thread and count against caps.

## Dispatch

A job may start when its project is under its `cap`, every `cap_groups` entry it belongs to is
under its `max`, and some manager account is under its hard line: every meter that governs the
job's model is below `quota.stop_at` (an account that also leads a project stops
`quota.lead_reserve` earlier, so manager work never starves a lead).

Accounts are ranked afresh on every dispatch, by pace rather than by raw room. A weekly meter is
allowed the share of its line that its elapsed days have earned, plus `quota.pace_slack`, so a quiet
day's share carries forward and a busy start is held back; the five-hour meter may use its whole
line. An account's headroom is the least, over its governing meters, of that allowance less what is
used. The account with the most headroom takes the job; when every account is past its pace, the
one with the most room under its hard line does. Reset times come from `/usage` (`resets Dec 14 at
12pm (UTC)`); a week whose reset cannot be read is paced as just begun, so the account is held
back rather than favoured, and `fleet quota` says so.

An issue stays where its context is: a job goes back to the account its last job on the same issue
ran on, unless that account is past its pace while another is not, or another has more than
`quota.switch_margin` more headroom. The job runs on the model the project's `models` names for its
kind.

## Setup

```sh
cp fleet.example.toml ~/fleet/fleet.toml   # fill in project ids and the skills pin
fleet check
fleet setup --socat-dir "$(nix build --no-link --print-out-paths nixpkgs#socat)/bin" --dry-run
```

Adding an account is one `[accounts]` line after signing it in once
(`CLAUDE_CONFIG_DIR=~/.claude.<id> claude`, then `/login`). Adding a project is its block, the
repo attached in the Claude project's settings, and `fleet setup`.

## Building

`nix-build` in this directory builds it from the lockfile and runs the tests. With the pinned
toolchain (`rust-toolchain.toml`), the gates are:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test            # or: cargo nextest run --profile ci
cargo deny check      # advisories, licences, duplicate versions, sources
```

`main.rs` parses (`cli.rs`) and dispatches; `commands/` holds one function per subcommand, which
reads what it needs and prints; everything under them is pure and takes its inputs as arguments,
with `system.rs` the one place that reads the caller's environment or runs a child process.
`tests/cli.rs` drives the built binary end to end, and `src/setup/testdata` holds the exact files a
bridge gets. Lints and tool configs are adapted from TheGrid's; Rust here follows the agents repo's
Rust skills (`writing-idiomatic-rust` and the skills it names).

The `/usage` format and model scoping follow relay's reader (`relay/src/harness/claude.rs`).
