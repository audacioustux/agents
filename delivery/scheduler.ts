import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, realpathSync, renameSync, writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import { type agents, artifact, quotaDelay, type Job, type Workflow } from "./workflow";
import { drain } from "./rolling";
import { capacity, enableCache } from "./resources";

type Assignment = { name: string; kind: keyof typeof agents; task: string };
type Routes = Readonly<Record<string, string | undefined>>;
const roles = { write: "task", review: "slow", research: "smol" } as const;

// The process holding this lock also owns every SDK worker.
export function lockScheduler(root: string) {
  const fd = openSync(join(root, "scheduler.lock"), "a", 0o600);
  const lock = Bun.spawnSync(["flock", "-n", "3"], { stdio: ["ignore", "ignore", "inherit", fd] });
  if (lock.exitCode !== 0) {
    closeSync(fd);
    throw Error("Another delivery scheduler is active or flock unavailable");
  }
  return fd;
}

function identity(selector: string | undefined) {
  if (!selector) throw Error("Configure direct global task, smol and slow roles with explicit effort levels");
  if (!/^[\w.-]+\/[\w./-]+:(low|medium|high|xhigh|max)$/.test(selector) || /(?:^|\/)auto(?:\/|:)/i.test(selector))
    throw Error(`Use exact provider/model:effort roles, not aliases or combos: ${selector}`);
  return selector.split(":")[0];
}

export function enqueue(wf: Workflow, jobs: Assignment[], routes: Routes) {
  if (!Array.isArray(jobs) || !jobs.length) throw Error("Expected a non-empty array of assignments");
  if (new Set(jobs.map(j => j.name)).size !== jobs.length) throw Error("Duplicate job names");
  const writer = identity(routes.task).split("/").at(-1);
  if (jobs.some(j => j.kind === "review") && identity(routes.slow).split("/").at(-1) === writer)
    throw Error("Configure an independent slow model for review");
  const base = wf.clean();
  wf.db.transaction(() => {
    for (const { name, kind, task } of jobs) {
      if (typeof name !== "string" || !/^[A-Za-z][A-Za-z0-9]{0,31}$/.test(name) ||
          !Object.hasOwn(roles, kind) || typeof task !== "string" || !task.trim())
        throw Error("Supply {name,kind:write|review|research,task} with alphanumeric names of 1–32 characters");
      const selector = routes[roles[kind]];
      if (!selector) throw Error(`Missing operator role: ${roles[kind]}`);
      identity(selector);
      if (wf.db.query("SELECT 1 FROM jobs WHERE name=?").get(name)) {
        const prior = wf.job(name);
        if (prior.kind !== kind || prior.prompt !== task || prior.base !== base || prior.selector !== selector)
          throw Error(`Assignment, route or base changed: ${name}; use a fresh name`);
        if (prior.state === "abandoned") throw Error(`Retired job: ${name}; use a fresh name`);
        continue;
      }
      wf.db.run("INSERT INTO jobs(name,base,needs,state,prompt) VALUES(?,?,'[]','planned',?)", [name, base, task]);
      wf.db.run("INSERT INTO scheduled(name,kind,selector) VALUES(?,?,?)", [name, kind, selector]);
    }
  }).immediate();
}

export function assignments(wf: Workflow, jobs: Assignment[]) {
  return jobs.filter(j => wf.job(j.name).state === "planned");
}

// Bind the exact approved assignment and the worker identity before opening
// its workspace. There is no coordinator tool call to reserve or rewrite.
export function claim(wf: Workflow, name: string, wave: string, session: { id: string; file: string }) {
  const base = wf.clean();
  const call = `sdk-${crypto.randomUUID()}`;
  return wf.db.transaction(() => {
    if (!wf.db.run("UPDATE scheduled SET wave=? WHERE name=? AND wave IS NULL", [wave, name]).changes ||
        !wf.db.run(`UPDATE jobs SET state='claimed',session=?,file=?,call=?,item=0,agent=name
          WHERE name=? AND state='planned' AND base=? AND digest IS NULL`,
          [session.id, session.file, call, name, base]).changes)
      throw Error(`Already claimed or stale: ${name}`);
    return wf.job(name);
  }).immediate();
}

function sealPath(job: Job) {
  return join(job.file.slice(0, -6), `${job.agent}.complete`);
}

// The SDK writes patches in place. Publish a digest only after it has closed
// the complete patch, so recovery cannot accept a valid-looking prefix.
export function sealResult(job: Job) {
  const result = artifact(job);
  const path = sealPath(job);
  writeFileSync(path + ".tmp", `${job.call} ${result.digest}`, { flag: "wx", mode: 0o600 });
  renameSync(path + ".tmp", path);
  return result;
}

function captureResult(wf: Workflow, job: Job, { digest, answer } = artifact(job)) {
  if (job.call.startsWith("sdk-") && readFileSync(sealPath(job), "utf8") !== `${job.call} ${digest}`)
    throw Error(`Completion digest changed: ${job.name}`);
  wf.db.transaction(() => {
    if (!wf.db.run(`UPDATE jobs SET digest=?,state=? WHERE name=? AND call=? AND state='claimed' AND digest IS NULL`,
      [digest, answer === null ? "claimed" : "reported", job.name, job.call]).changes) throw Error("Claim moved");
    wf.db.run("UPDATE scheduled SET answer=? WHERE name=?", [answer, job.name]);
  }).immediate();
}

export function reconcile(wf: Workflow, wave: string) {
  if (readdirSync(join(wave, "wt")).length) throw Error(`Inspect retained workspaces in ${wave}/wt`);
  const errors: string[] = [];
  for (const { name } of wf.db.query<{ name: string }, [string]>("SELECT name FROM scheduled WHERE wave=?").all(wave)) {
    const job = wf.job(name);
    if (job.state === "abandoned" || job.digest) continue;
    if (job.state === "reserved") {
      // Older coordinators could stop before committing a dispatch.
      wf.db.transaction(() => {
        if (wf.db.run("UPDATE jobs SET state='planned' WHERE name=? AND state='reserved'", [name]).changes)
          wf.db.run("UPDATE scheduled SET wave=NULL WHERE name=?", [name]);
      }).immediate();
      continue;
    }
    try {
      if (job.call.startsWith("sdk-") && !existsSync(sealPath(job))) {
        deferQuota(wf, job);
      } else {
        captureResult(wf, job);
      }
    } catch (error) { errors.push(`${name}: ${error}`); }
  }
  if (errors.length) throw Error(errors.join("\n"));
}

export function deferQuota(wf: Workflow, job: Job) {
  const wait = quotaDelay(job);
  if (!wait) throw Error(`Unconfirmed failure for ${job.name}; inspect ${job.file} and delivery status`);
  const until = Date.now() + wait;
  const route = identity(job.selector!);
  wf.db.transaction(() => {
    if (!wf.db.run(`UPDATE jobs SET state='planned',attempt=attempt+1,session=NULL,file=NULL,call=NULL,item=NULL,agent=NULL
      WHERE name=? AND call=? AND state='claimed' AND digest IS NULL`, [job.name, job.call]).changes)
      throw Error("Claim moved");
    wf.db.run("UPDATE scheduled SET wave=NULL WHERE name=?", [job.name]);
    wf.db.run(`INSERT INTO rate_limits(route,retry_at,evidence) VALUES(?,?,?) ON CONFLICT(route)
      DO UPDATE SET retry_at=excluded.retry_at,evidence=excluded.evidence WHERE excluded.retry_at>retry_at`,
      [route, until, join(job.file.slice(0, -6), job.agent + ".jsonl")]);
  }).immediate();
  console.error(`${job.name}: ${route} rate limited until ${new Date(until).toISOString()}`);
}

export async function schedule(wf: Workflow, path: string, limit: number) {
  if (!Number.isInteger(limit) || limit < 1 || limit > 16) throw Error("Worker limit must be 1–16");
  if (path === "-" && process.stdin.isTTY) throw Error("Pipe a JSON array to run - or supply a jobs file");
  const jobs: Assignment[] = JSON.parse(path === "-" ? await Bun.stdin.text() : readFileSync(path, "utf8"));
  const state = join(homedir(), ".local/state/omp-delivery");
  mkdirSync(state, { recursive: true, mode: 0o700 });
  const root = realpathSync(state);
  const fd = lockScheduler(root);
  const controller = new AbortController();
  const { signal } = controller;
  const cancel = () => controller.abort();
  const signals = ["SIGTERM", "SIGHUP", "SIGINT"] as const;
  for (const event of signals) process.on(event, cancel);
  const previous = process.env.OMP_WORKTREE_DIR;
  try {
    const { operatorSettings, workers } = await import("./worker");
    const { settings, maxConcurrency, costGate } = await operatorSettings(wf.repo);
    limit = Math.min(limit, maxConcurrency);
    const routes = settings.getModelRoles();
    enqueue(wf, jobs, routes);
    const pending = new Set<string>();
    for (const { name } of jobs) {
      const job = wf.job(name);
      if (job.wave && !job.digest) pending.add(job.wave);
    }
    for (const wave of pending) reconcile(wf, wave);
    let queue = assignments(wf, jobs);
    let cache: boolean | undefined;
    const cooldown = wf.db.query<{ retry_at: number }, [string]>("SELECT retry_at FROM rate_limits WHERE route=?");
    const retryAt = (j: Assignment) => cooldown.get(identity(routes[roles[j.kind]]))?.retry_at ?? 0;
    let dispatched = 0;
    // One bounded retry pass, in new slots. Never sleep through a long reset.
    for (let pass = 0; queue.length && pass < 2; pass++) {
      const wait = queue.reduce((first, job) => Math.min(first, retryAt(job)), Infinity) - Date.now();
      if (wait > 60_000) break;
      if (wait > 0) await delay(wait, undefined, { signal });
      const wave = mkdtempSync(join(root, "run-"));
      const wt = join(wave, "wt");
      mkdirSync(wt);
      process.env.OMP_WORKTREE_DIR = wt;
      const pool = await workers(wf.repo, wave, settings, costGate, signal);
      try {
        const ready = queue.filter(j => retryAt(j) <= Date.now());
        for (const kind of new Set(ready.map(j => j.kind))) await pool.preflight(kind, routes[roles[kind]]!);
        cache ??= enableCache(wf.repo);
        console.log(JSON.stringify({ wave, cache, limit }));
        await drain(ready, reflected => capacity(root, limit, reflected), async (j, started) => {
          if (retryAt(j) > Date.now()) return;
          costGate.admit();
          const job = claim(wf, j.name, wave, pool);
          dispatched++;
          console.log(JSON.stringify({ started: job.name, attempt: job.attempt }));
          const result = await pool.run(job.name, j.kind, job.prompt, job.selector!, job.call, job.base,
            started, () => sealResult(job));
          if (result) captureResult(wf, job, result);
          else deferQuota(wf, job);
        }, { signal });
        if (readdirSync(wt).length) throw Error(`Inspect retained workspaces in ${wt}`);
      } finally {
        pool.close();
      }
      queue = assignments(wf, queue);
    }
    const missing = jobs.filter(j => !wf.job(j.name).digest);
    if (missing.length) throw Error(`Incomplete: ${missing.map(j => j.name).join(", ")}; inspect delivery status and rerun after reset`);
    console.log(JSON.stringify({ captured: jobs.length, dispatched }));
  } finally {
    if (previous === undefined) delete process.env.OMP_WORKTREE_DIR;
    else process.env.OMP_WORKTREE_DIR = previous;
    for (const event of signals) process.off(event, cancel);
    closeSync(fd);
  }
}
