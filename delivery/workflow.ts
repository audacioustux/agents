import { Database } from "bun:sqlite";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, readdirSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import { tmpdir } from "node:os";

export function git(cwd: string, args: string[], stdin?: Uint8Array, index?: string) {
  const result = Bun.spawnSync(["git", "--no-replace-objects", ...args], {
    cwd,
    stdin,
    env: index ? { ...process.env, GIT_INDEX_FILE: index } : process.env,
  });
  if (result.exitCode !== 0) throw Error(result.stderr.toString().trim() || `git ${args[0]} failed`);
  return result.stdout.toString().trim();
}

function key(name: string) {
  if (!/^[A-Za-z][A-Za-z0-9_-]{0,63}$/.test(name)) throw Error(`Invalid delivery name: ${name}`);
  return name;
}

interface Run {
  file: string;
  id: string;
  generation: string;
}
export interface Job {
  name: string;
  base: string;
  attempt: number;
  state: string;
  needs: string;
  file: string;
  call: string;
  agent: string;
  prompt: string;
  train: string;
  digest: string | null;
  wave: string | null;
  selector: string | null;
  kind: string | null;
}
interface Receipt {
  commit: string;
  tree: string;
  mode: string;
  environment: string;
  argv: string[];
  exitCode: number;
}
const accepted = "refs/omp-delivery/accepted";
function candidate(name: string) {
  return `refs/omp-delivery/candidates/${key(name)}`;
}

export const agents = { write: "task", review: "reviewer", research: "scout" } as const;
export const context = "Follow your assignment independently. Use read, glob and grep only; writers may also use edit and write. No delegation or commands.";

function transcript(job: Job) {
  if (!job.agent || !job.file.endsWith(".jsonl")) throw Error(`Unknown dispatch for ${job.name}`);
  const dir = job.file.slice(0, -6);
  const path = join(dir, key(job.agent));
  if (!existsSync(path + ".jsonl")) throw Error(`Missing transcript for ${job.name}; inspect ${dir} before abandoning the attempt`);
  const records = readFileSync(path + ".jsonl", "utf8")
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line));
  const init = records.find((r) => r.type === "session_init");
  if (
    !init?.isolated ||
    init.parentToolCallId !== job.call ||
    (init.task !== job.prompt && init.task !== `Complete assignment thoroughly:\n\n${job.prompt}`)
  ) {
    throw Error(`Unconfirmed isolated result for ${job.name}; inspect ${path}.jsonl`);
  }
  if (job.selector) {
    const [identity, level] = job.selector.split(":");
    const header = records.find(r => r.type === "session");
    const levels = records.filter(r => r.type === "thinking_level_change");
    if (
      !job.wave || header?.parentSession !== job.file ||
      !resolve(header.cwd).startsWith(join(job.wave, "wt") + sep) ||
      init.agent !== agents[job.kind as keyof typeof agents] || init.context !== context ||
      init.perCallModel !== true || init.perCallModelIdentity !== identity ||
      init.perCallThinkingLevel !== level || init.resolvedModel !== job.selector ||
      !levels.length || levels.some(r => r.thinkingLevel !== level) ||
      records.some(r => r.type === "model_change" && (r.model !== identity || r.resolvedModelIsFallback)) ||
      records.some(r => r.type === "message" && r.message.role === "assistant" &&
        `${r.message.provider}/${r.message.model}` !== identity)
    ) throw Error(`Unconfirmed route or workspace for ${job.name}`);
  }
  return { dir, path, records };
}

// A rejected first request is retryable. Even one tool call, partial answer,
// missing evidence or a different route makes replay unsafe.
export function quotaDelay(job: Job) {
  const { dir, records } = transcript(job);
  if (!job.selector || readdirSync(dir).some(n => n.startsWith(job.agent + ".") && n.endsWith(".patch"))) return;
  const messages = records.filter(r => r.type === "message" && r.message.role !== "user");
  if (!messages.length) return;
  let delay = 0;
  for (const { message } of messages) {
    if (message.role !== "assistant" || message.stopReason !== "error" || message.content.length ||
        !(message.errorStatus === 429 || (message.errorStatus === 402 && /quota/i.test(message.errorMessage)))) return;
    const hint = /retry-after(-ms)?\s*[=:]\s*(\d+(?:\.\d+)?)/i.exec(message.errorMessage);
    if (!hint && (message.errorStatus === 402 || /retry-after/i.test(message.errorMessage))) return;
    delay = Math.max(delay, hint ? Math.ceil(Number(hint[2]) * (hint[1] ? 1 : 1000)) : 60_000);
  }
  return Number.isSafeInteger(delay) && delay < 8e15 ? Math.max(1000, delay) : undefined;
}

export function artifact(job: Job) {
  const { dir, path, records } = transcript(job);
  const last = records.findLast(r => r.type === "message" && r.message.role === "assistant")?.message;
  if (last?.stopReason !== "stop") throw Error(`Unconfirmed isolated result for ${job.name}; inspect ${path}.jsonl`);
  const patches = readdirSync(dir).filter((n) => n.startsWith(job.agent + ".") && n.endsWith(".patch"));
  if (patches.length !== 1 || patches[0] !== job.agent + ".patch")
    throw Error("Expected one root patch; inspect nested or missing changes manually");
  const patch = readFileSync(path + ".patch");
  const report = job.kind && job.kind !== "write";
  if (report ? patch.length !== 0 : !patch.length) throw Error(`Unexpected patch size for ${job.name}`);
  const answer = report ? last.content.filter((part: { type: string }) => part.type === "text")
    .map((part: { text: string }) => part.text).join("\n").trim() : null;
  if (report && !answer) throw Error(`Missing answer for ${job.name}`);
  return { patch, answer, digest: createHash("sha256").update(answer ?? patch).digest("hex") };
}

export class Workflow {
  readonly db: Database;
  readonly common: string;
  constructor(
    readonly repo: string,
    readonly inspect = false,
  ) {
    if (
      process.env.GIT_DIR ||
      process.env.GIT_INDEX_FILE ||
      process.env.GIT_WORK_TREE ||
      process.env.GIT_COMMON_DIR
    )
      throw Error("Launch outside Git hooks with a normal checkout");
    this.common = realpathSync(resolve(repo, git(repo, ["rev-parse", "--git-common-dir"])));
    this.db = new Database(join(this.common, "omp-delivery.sqlite"), { readonly: inspect, create: !inspect });
    if (inspect) return;
    this.db.exec(`PRAGMA busy_timeout=5000; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
      CREATE TABLE IF NOT EXISTS jobs(
        name TEXT PRIMARY KEY, base TEXT NOT NULL, needs TEXT NOT NULL, state TEXT NOT NULL,
        attempt INTEGER NOT NULL DEFAULT 1, session TEXT, generation TEXT, file TEXT,
        call TEXT, item INTEGER, prompt TEXT, agent TEXT, digest TEXT, train TEXT,
        UNIQUE(session,call,item), UNIQUE(file,agent));
      CREATE TABLE IF NOT EXISTS scheduled(
        name TEXT PRIMARY KEY REFERENCES jobs(name), kind TEXT NOT NULL CHECK(kind IN ('write','review','research')),
        selector TEXT NOT NULL, wave TEXT, answer TEXT);
      CREATE TABLE IF NOT EXISTS rate_limits(
        route TEXT PRIMARY KEY, retry_at INTEGER NOT NULL, evidence TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS trains(name TEXT PRIMARY KEY, revision TEXT NOT NULL UNIQUE, base TEXT NOT NULL, receipt TEXT, rejected INTEGER NOT NULL DEFAULT 0);
    `);
  }
  head() {
    return git(this.repo, ["rev-parse", "--verify", "HEAD"]);
  }
  clean() {
    // A sibling may be cloning .git while status creates and removes index.lock.
    if (git(this.repo, ["--no-optional-locks", "status", "--porcelain", "--untracked-files=normal"]))
      throw Error("Use a clean, dedicated checkout");
    return this.head();
  }
  job(name: string) {
    const row = this.db.query<Job, [string]>(
      "SELECT jobs.*,kind,selector,wave FROM jobs LEFT JOIN scheduled USING(name) WHERE name=?",
    ).get(key(name));
    if (!row) throw Error(`Plan ${name} first`);
    return row;
  }
  plan(name: string, needs: string[]) {
    for (const dep of needs) this.job(dep);
    this.db.run("INSERT INTO jobs(name,base,needs,state) VALUES(?,?,?,'planned')", [
      key(name),
      this.clean(),
      JSON.stringify(needs),
    ]);
  }
  bind(id: string, generation: string, call: string, item: number, agent: string) {
    const r = this.db.run(
      `UPDATE jobs SET agent=? WHERE session=? AND generation=? AND call=? AND item=?
      AND state='claimed' AND agent IS NULL AND base=?`,
      [key(agent), id, generation, call, item, this.clean()],
    );
    if (r.changes !== 1) throw Error("Spawn without a matching unbound claim");
  }
  abandon(name: string, attempt: number) {
    const r = this.db.run(
      "UPDATE jobs SET state='abandoned' WHERE name=? AND attempt=? AND state IN ('planned','reserved','claimed')",
      [key(name), attempt],
    );
    if (!r.changes) throw Error("Not a pending attempt");
  }
  train(name: string) {
    const t = this.db
      .query<{ revision: string; base: string; receipt: string | null }, [string]>(
        "SELECT * FROM trains WHERE name=? AND rejected=0",
      )
      .get(key(name));
    if (!t || t.revision !== git(this.repo, ["rev-parse", candidate(name)]))
      throw Error("Unknown or moved candidate");
    return t;
  }
  reject(name: string, expected: string) {
    this.db
      .transaction(() => {
        if (this.train(name).revision !== expected) throw Error("Wrong candidate revision");
        if (this.db.query("SELECT 1 FROM trains WHERE base=? AND rejected=0").get(expected))
          throw Error("Reject dependent trains first");
        if (
          this.db.query("SELECT 1 FROM jobs WHERE train=? AND state='accepted'").get(name) ||
          git(this.repo, ["for-each-ref", "--contains", expected, "--format=%(refname)", accepted])
        )
          throw Error("Cannot reject an accepted candidate");
        this.db.run("UPDATE trains SET rejected=1, receipt=NULL WHERE name=?", [name]);
        this.db.run("UPDATE jobs SET state='claimed',train=NULL WHERE train=?", [name]);
      })
      .immediate();
  }
  build(name: string, jobs: string[], after?: string) {
    if (!jobs.length || new Set(jobs).size !== jobs.length) throw Error("Specify distinct claimed jobs");
    const source = this.clean();
    const base = after ? this.train(after).revision : source;
    git(this.repo, ["merge-base", "--is-ancestor", source, base]);
    const dir = mkdtempSync(join(tmpdir(), "omp-index-"));
    const index = join(dir, "index");
    try {
      git(this.repo, ["read-tree", base], undefined, index);
      const inputs = jobs.map((id) => {
        const job = this.job(id);
        if (job.state !== "claimed" || job.base !== source) throw Error(`Wrong state or revision for ${id}`);
        if (job.selector && (!job.digest || job.kind !== "write")) throw Error(`Not a captured writer: ${id}`);
        const { patch, digest } = artifact(job);
        if (job.digest && job.digest !== digest) throw Error(`Captured patch changed for ${id}`);
        git(this.repo, ["apply", "--cached", "-"], patch, index);
        return { id, digest };
      });
      const tree = git(this.repo, ["write-tree"], undefined, index);
      if (tree === git(this.repo, ["rev-parse", base + "^{tree}"])) throw Error("Empty candidate");
      const rev = git(this.repo, [
        "commit-tree",
        tree,
        "-p",
        base,
        "-m",
        `Candidate ${key(name)}: ${jobs.join(", ")}`,
      ]);
      this.db
        .transaction(() => {
          if (this.clean() !== source || (after && this.train(after).revision !== base))
            throw Error("Base moved during construction");
          this.db.run("INSERT INTO trains(name,revision,base) VALUES(?,?,?)", [name, rev, base]);
          for (const { id, digest } of inputs) {
            if (
              !this.db.run(
                "UPDATE jobs SET state='candidate',train=?,digest=? WHERE name=? AND state='claimed'",
                [name, digest, id],
              ).changes
            )
              throw Error(`Claim changed: ${id}`);
          }
          // Create only. A crash here can leave an orphan ref, never an overwritten candidate.
          git(this.repo, ["update-ref", candidate(name), rev, ""]);
        })
        .immediate();
      return rev;
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
  beginCheck(name: string) {
    const { revision } = this.train(name);
    const token = crypto.randomUUID();
    this.db.run("UPDATE trains SET receipt=? WHERE name=?", [token, name]);
    return { revision, token };
  }
  record(name: string, token: string, result: Receipt) {
    const { revision } = this.train(name);
    if (
      result.exitCode !== 0 ||
      result.commit !== revision ||
      result.tree !== git(this.repo, ["rev-parse", revision + "^{tree}"])
    )
      throw Error("Check failed or checked a different revision");
    const payload = JSON.stringify(result);
    if (
      !this.db.run("UPDATE trains SET receipt=? WHERE name=? AND receipt=?", [payload, name, token]).changes
    )
      throw Error("Check was superseded");
    return createHash("sha256").update(payload).digest("hex");
  }
  accept(name: string, revision: string, proof: string) {
    this.db
      .transaction(() => {
        const train = this.train(name);
        if (
          revision !== train.revision ||
          !train.receipt?.startsWith("{") ||
          createHash("sha256").update(train.receipt).digest("hex") !== proof
        )
          throw Error("Supply the exact candidate and successful check receipt");
        const current = git(this.repo, ["for-each-ref", "--format=%(objectname)", accepted]);
        if (current !== revision) {
          const prior = this.db
            .query("SELECT name FROM trains WHERE revision=? AND rejected=0")
            .get(train.base);
          if (
            this.clean() !== train.base ||
            (current && current !== train.base) ||
            (prior && current !== train.base)
          )
            throw Error("Integration base moved");
          git(this.repo, ["update-ref", accepted, revision, current]);
        }
        this.db.run("UPDATE jobs SET state='accepted' WHERE train=?", [name]);
      })
      .immediate();
  }
}

export function admit(wf: Workflow, run: Run, call: string, input: unknown) {
  if (!input || typeof input !== "object" || !("tasks" in input) || ("tools" in input && input.tools))
    throw Error("Expected a task batch");
  const items = input.tasks;
  if (!run.file || !call || !Array.isArray(items) || !items.length)
    throw Error("Use a persistent session and a tasks array");
  const base = wf.clean();
  wf.db
    .transaction(() => {
      for (const [index, value] of items.entries()) {
        const item: unknown = value;
        if (
          !item ||
          typeof item !== "object" ||
          !("name" in item) ||
          typeof item.name !== "string" ||
          !("isolated" in item) ||
          item.isolated !== true ||
          !("task" in item) ||
          typeof item.task !== "string" ||
          !item.task.trim() ||
          ("tools" in item && item.tools)
        )
          throw Error("Expected named isolated tasks without custom tools");
        const job = wf.job(item.name);
        if (job.base !== base || job.selector || job.state !== "planned")
          throw Error(`Already claimed or stale: ${job.name}`);
        for (const dep of JSON.parse(job.needs)) {
          const prev = wf.job(dep);
          if (prev.state !== "accepted") throw Error(`Waiting on ${dep}`);
          git(wf.repo, ["merge-base", "--is-ancestor", wf.train(prev.train).revision, base]);
        }
        wf.db.run(
          `UPDATE jobs SET state='claimed',session=?,generation=?,file=?,call=?,item=?,prompt=? WHERE name=?`,
          [run.id, run.generation, run.file, call, index, item.task, job.name],
        );
      }
    })
    .immediate();
}
