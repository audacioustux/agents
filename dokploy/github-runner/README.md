# GitHub Actions runners on Dokploy

Dokploy Compose deployment for self-hosted GitHub Actions runner pools
(`myoung34/github-runner`). Self-hosted runner minutes are free on every
GitHub plan; jobs run here instead of drawing on the hosted-runner quota.

## Pools

| Service | Scope | Label | Replicas |
|---|---|---|---|
| `runner-tickify-nonprod` | org `stage-crew` | `dokploy-tickify-nonprod`, `dokploy-tickify-train` | 1 (10 CPUs) |
| `runner-tickify-train` | org `stage-crew` | `dokploy-tickify-train` only | 1 (10 CPUs) |
| `runner-tickify` | org `stage-crew` | `dokploy-tickify` only | 1 (4 CPUs, 8 GB) |
| `runner-optics` | org `nobinalo` | `dokploy-optics` only | 2 (4 CPUs each, default weight) |
| `runner-optics-main` | org `nobinalo` | `dokploy-optics-main` only | 2 (4 CPUs each, default weight): Optics' full Check on main |
| `runner-thegrid` | org `nobinalo` | `dokploy-thegrid` only | 2 (4 CPUs each, idle cores only) |

A runner registers to exactly one scope, so each pool is its own service;
scaling is its `deploy.replicas`. Add pools only for repos whose jobs are
container-clean. TheGrid's first pool was retired on 2026-08-29 for that
reason: its CI then ran the io_uring, O_DIRECT and seccomp tests, which keep
colliding with container confinement. Since 2026-12-07 those tests run on n7
(the `guards (n7)` status), and the jobs left in its ci.yml reach none of
them, so `runner-thegrid` is back for those jobs only.

Org scope means a pool's runners are offered to every repository of that
organisation, not just the one the pool was built for. The labels are what
keep the pools apart: only a job asking for `dokploy-tickify-nonprod` can
take the nonprod pool. A runner group restricted to selected repositories
would narrow the scope further, at the cost of managing the group by hand
alongside the labels.

### Runner groups

Org scope alone offers a pool to every repository of its organisation, and
the pools hold the host's Docker socket and run jobs as root. Each pool is
therefore in a runner group of its own, which restricts it to the
repositories — and, for the Optics pool, the workflows — that should use it:

| Pool | Group | Repositories | Allowed workflows |
|---|---|---|---|
| `runner-tickify-nonprod`, `runner-tickify-train`, `runner-tickify` | `tickify-ci` (stage-crew) | `stage-crew/tickify` | any workflow in that repo |
| `runner-optics`, `runner-optics-main`, `runner-thegrid` | `grid-ci` (nobinalo) | `nobinalo/Optics`, `nobinalo/TheGrid` | Optics' `check.yml`, `dev-shell.yml`; TheGrid's `ci.yml` (Optics' `pr.yml`, not on that list, took grid-ci's runners on 12 Dec 2026: run 48980322455) |

`RUNNER_GROUP` in the compose file is what puts a pool's runners in that
group on every registration; without it they land in the organisation's
Default group, which offers them to every repository.

The Default group of both organisations is set to *selected repositories*
with none selected, so a runner that registers without a group is offered
to nobody — a visible failure rather than a silent one.

## Files

- `compose.yml` — Dokploy Compose definition.
- `.env.example` — required secrets; paste into Dokploy environment variables.

## Deploy

1. In Dokploy, create a project and add a Compose service.
2. Point the service at this repo path: `dokploy/github-runner`.
3. Use `compose.yml` as the Compose file.
4. Set the variables from `.env.example` in Dokploy env, every one of them:
   a missing token fails the whole deploy, and the running pools stay as
   they are. Each pool reads `<POOL>_ORG_ACCESS_TOKEN`
   (`TICKIFY_…`, `NOBINALO_…`). A deployment set up before these names has
   tickify's as `REPO_URL` and `ACCESS_TOKEN`: rename them
   `TICKIFY_REPO_URL` and `TICKIFY_ACCESS_TOKEN`, and add
   `OPTICS_REPO_URL` and `OPTICS_ACCESS_TOKEN`, before redeploying. The
   current names replace that set with one org-scoped token per organisation;
   `TICKIFY_REPO_URL` and `OPTICS_REPO_URL` are no longer read and can go.
5. Deploy. Runners appear under each organisation's Settings → Actions →
   Runners, named `dokploy-tickify-nonprod-…`, `dokploy-tickify-…`,
   `dokploy-optics-…` and `dokploy-thegrid-…`.

## Runtime

- Image: `myoung34/github-runner:ubuntu-noble`; one replica = one concurrent
  job.
- Docker (tickify only): host socket mounted and host networking —
  workflow `services:` containers (Tickify's CI runs postgres:18 and
  redis:8) run as siblings on the host daemon. Optics' jobs start no
  containers, so its pool has neither, and runs on the stack's own network.
- Secrets: each pool is given only its own organisation's token. The image
  un-exports `ACCESS_TOKEN`, but any other variable reaches every job, so a
  shared `.env` would hand each pool's `<POOL>_ORG_ACCESS_TOKEN` to the
  other's jobs. A pool's own token stays readable by its root jobs
  (`/proc/1/environ`).
- CPU: Optics' replicas run at the default weight, as tickify's CI does
  (owner, 12 Dec 2026: over-committing this host is fine). At weight 64 they
  took only idle cores, and beside tickify's back-to-back CI one Optics check
  took 8 h 20 min (run 48670378875). With every pool busy and production
  idle, Optics now gets about 8 cores (4 a replica, its cap) and tickify's CI
  about 10. TheGrid's replicas still borrow idle cores at weight 64. If
  tickify's units hit their caps, lower Optics' weight again.
- Optics' two pools (12 Dec 2026) and tickify's CI pool `runner-tickify-nonprod` (14 Dec 2026) are ephemeral (one job a registration, a fixed `RUNNER_WORKDIR`: compose.yml says why); the others are persistent. Persistent runners, container-local state: each replica self-registers on
  start and deregisters on graceful stop (the 60 s grace period exists for
  that trap), so redeploys don't leak offline duplicates. `/nix` stays warm
  for the replica's lifetime and is cold after a redeploy — a shared volume
  is off the table because concurrent replicas would race the store's
  sqlite db.

## Pointing workflows at a pool

Tickify: `runs-on: dokploy-tickify-nonprod` for every job but production's,
`runs-on: dokploy-tickify` for production's.
Trains and main take `runs-on: dokploy-tickify-train` (15 Dec 2026), a
runner no PR job requests, so a train never waits behind PR runs; it sits
idle while no train or main run is queued. `runner-tickify-nonprod` carries
that label as well, so a train's second shard takes whichever runner frees
first. Order: deploy this compose
first, then route tickify's ci.yml; the other way round, a train or main
run requests a label no runner has and waits until the runner arrives. GitHub has no job priority, so a
runner only production requests is what keeps a production deploy from
queueing behind CI's shards: each label is carried by one service alone, so no
production job can take a CI runner and no CI job can take production's. Keep
hosted and self-hosted interchangeable by reverting that one line to
`ubuntu-latest`.

`runner-tickify` is one replica: production's jobs queue behind each other,
never behind CI. It has no Docker socket and no host network, which tickify's
CI needs for its service containers, so a job of CI that requested
`dokploy-tickify` would fail at "Initialize containers" there. Deploy this
compose only once tickify's workflows request `-nonprod` for everything but
production's jobs (tickify's `ci/prod-runner-labels`); until then the CI pool
is the only runner with the bare label, and tickify's CI relies on it.

CPU: the services' limits sum to 48 CPUs on the host's 20 (production 4, CI
1 x 10 and trains 1 x 10, Optics 2 x 4 for pull requests and 2 x 4 for main, TheGrid 2 x 4). The owner allowed 32 on 20 Oct;
TheGrid's 8 run at a small weight (64), on idle cores. A limit is a cap and
not a reservation, and a busy host divides CPU by weight: production's runner,
at the default weight beside CI's two replicas and Optics' two, all at the
default, is owed about 3.9 cores with everything busy, about its limit of 4. Production's runner
shares the host, the repository and the access token with the CI pool, whose
jobs hold the Docker socket and run as root; that isolation is deferred.

TheGrid chooses the same way, with `CI_RUNNER`: set it to `dokploy-thegrid`.
Its `ci.yml` also takes a `runner` input on a manual run, to try the pool on
one run before the variable moves every run there.

Optics chooses with a repository variable instead:
`runs-on: ${{ vars.CHECK_RUNNER || 'ubuntu-latest' }}`. Set `CHECK_RUNNER`
to `dokploy-optics` once its runners show as online, and unset it to go
back to hosted runners. A job sent to a pool with no runner online waits in
the queue rather than falling back.
`CHECK_MAIN_RUNNER`, set to `dokploy-optics-main`, sends main's full Check
(`check.yml`) to `runner-optics-main`, so a pull request's gate (`pr.yml`, on
`CHECK_RUNNER`) never waits behind it; unset, main's run falls back to
`CHECK_RUNNER`.
