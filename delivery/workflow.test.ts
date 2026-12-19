import { afterEach, beforeEach, expect, test } from "bun:test";
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { Workflow, git, admit, context, quotaDelay } from "./workflow";
import delivery from "./extension";
import { enqueue, claim, sealResult, deferQuota, reconcile, assignments, lockScheduler } from "./scheduler";
import { closeSync } from "node:fs";

let dir: string, root: string, session: string, base: string, wf: Workflow;
const job = (name: string) => ({ name, isolated: true, task: `Change ${name}` });
const batch = (...names: string[]) => ({ tasks: names.map(job) });
function request(input: unknown, call = "call", id = "session") {
  admit(wf, { file: session, id, generation: "run" }, call, input);
}
function capture(name: string, index: number) {
  const key = `${name}-2`;
  wf.bind("session", "run", "call", index, key);
  const path = join(dir, "session", key);
  writeFileSync(
    path + ".jsonl",
    [
      { type: "session", cwd: "/scratch/" + key },
      { type: "session_init", isolated: true, parentToolCallId: "call", task: job(name).task },
      { type: "message", message: { role: "assistant", stopReason: "stop" } },
    ]
      .map((x) => JSON.stringify(x))
      .join("\n"),
  );
  writeFileSync(
    path + ".patch",
    `diff --git a/${name} b/${name}\nnew file mode 100644\n--- /dev/null\n+++ b/${name}\n@@ -0,0 +1 @@\n+${name}\n`,
  );
}
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "delivery-"));
  root = join(dir, "checkout");
  mkdirSync(root);
  session = join(dir, "session.jsonl");
  mkdirSync(join(dir, "session"));
  git(root, ["init", "-q", "-b", "main"]);
  git(root, ["config", "user.name", "Fixture"]);
  git(root, ["config", "user.email", "fixture@example.invalid"]);
  const tree = git(root, ["write-tree"]);
  base = git(root, ["commit-tree", tree, "-m", "base"]);
  git(root, ["update-ref", "refs/heads/main", base]);
  wf = new Workflow(root);
});
afterEach(() => {
  wf.db.close();
  rmSync(dir, { recursive: true, force: true });
});

const routes = { task: "test/writer:medium", smol: "test/writer:low", slow: "test/independent:high" };
const work: Parameters<typeof enqueue>[1] = [
  { name: "Alpha", kind: "write", task: "Change Alpha" },
  { name: "Audit", kind: "review", task: "Check the diff" },
];

test("one live wave owner, even across a scheduler crash with a surviving child", async () => {
  const fd = lockScheduler(dir);
  const child = Bun.spawn(["sh", "-c", "read line"], { stdio: ["pipe", "ignore", "ignore", fd] });
  closeSync(fd);
  try {
    expect(() => lockScheduler(dir)).toThrow(/active/);
  } finally {
    child.stdin.end();
    await child.exited;
  }
  closeSync(lockScheduler(dir));
});

test("rolling claims cannot bypass pinned assignments, change base or double dispatch", () => {
  expect(() => enqueue(wf, work, { ...routes, slow: "other/writer:high" })).toThrow(/independent/);
  expect(() => enqueue(wf, work, { ...routes, task: "test/auto/best:high" })).toThrow(/exact/);
  expect(() => enqueue(wf, work, { ...routes, task: "openrouter/auto:high" })).toThrow(/exact/);
  enqueue(wf, work, routes);
  enqueue(wf, work, routes);
  expect(() => enqueue(wf, [{ ...work[0], task: "Changed" }], routes)).toThrow(/changed/);
  expect(() => request(batch("Alpha"))).toThrow();
  const owner = { file: session, id: "session" };
  const first = claim(wf, "Alpha", dir, owner);
  expect([first.prompt, first.selector, first.agent]).toEqual([work[0].task, routes.task, "Alpha"]);
  expect(() => claim(wf, "Alpha", dir, owner)).toThrow(/claimed/);
  expect(() => wf.build("TooEarly", ["Alpha"])).toThrow();
  expect(assignments(wf, work)).toEqual([work[1]]);
  git(root, ["commit", "--allow-empty", "-qm", "move"]);
  expect(() => claim(wf, "Audit", dir, owner)).toThrow(/stale/);
  expect(wf.job("Audit").wave).toBeNull();
});

test("only a quota rejection before any tool or answer can reopen a claim", () => {
  enqueue(wf, work, routes);
  const owner = { file: session, id: "session" };
  const first = claim(wf, "Alpha", dir, owner);
  const path = join(dir, "session", "Alpha.jsonl");
  const write = (extra: object[]) => writeFileSync(path, [
    { type: "session", cwd: join(dir, "wt", "alpha"), parentSession: session },
    { type: "session_init", task: first.prompt, context, isolated: true, agent: "task", parentToolCallId: first.call,
      perCallModel: true, perCallModelIdentity: "test/writer", perCallThinkingLevel: "medium", resolvedModel: first.selector },
    { type: "thinking_level_change", thinkingLevel: "medium" }, ...extra,
    { type: "message", message: { role: "assistant", provider: "test", model: "writer", stopReason: "error",
      content: [], errorStatus: 429, errorMessage: "Retry budget exhausted after 1 retry: 429 quota exceeded retry-after-ms=120000" } },
  ].map(x => JSON.stringify(x)).join("\n"));
  for (const extra of [
    { role: "toolResult" },
    { role: "assistant", provider: "test", model: "writer", stopReason: "toolUse", content: [{ type: "toolCall" }] },
    { role: "assistant", provider: "test", model: "writer", stopReason: "stop", content: [{ type: "text", text: "done" }] },
  ]) {
    write([{ type: "message", message: extra }]);
    expect(() => deferQuota(wf, first)).toThrow();
    expect(assignments(wf, work)).toEqual([work[1]]);
  }
  write([]);
  const denied = readFileSync(path, "utf8");
  writeFileSync(path, denied.replace("retry-after-ms=120000", "Retry-After: 1.5"));
  expect(quotaDelay(first)).toBe(1500);
  writeFileSync(path, denied.replace("retry-after-ms=120000", "Retry-After: Mon, 21 Dec 2026 10:00:00 GMT"));
  expect(quotaDelay(first)).toBeUndefined();
  writeFileSync(path, denied);
  const before = Date.now();
  mkdirSync(join(dir, "wt"));
  reconcile(wf, dir);
  expect(wf.job("Alpha").attempt).toBe(2);
  expect(assignments(wf, work)).toEqual(work);
  const saved = wf.db.query<{ retry_at: number }, []>("SELECT retry_at FROM rate_limits WHERE route='test/writer'").get();
  expect(saved!.retry_at).toBeGreaterThanOrEqual(before + 120000);
  expect(() => deferQuota(wf, first)).toThrow(/moved/);
});

test("reconcile after teardown preserves complete siblings, denies switched models and changed patches", () => {
  enqueue(wf, work, routes);
  mkdirSync(join(dir, "wt"));
  for (const [i, t] of work.entries()) {
    const current = claim(wf, t.name, dir, { file: session, id: "session" });
    // Phase E stored native task call IDs, not SDK completion tokens.
    if (i) {
      current.call = "legacy";
      wf.db.run("UPDATE jobs SET call=? WHERE name=?", [current.call, t.name]);
    }
    const path = join(dir, "session", t.name);
    const [model, level] = current.selector!.split(":");
    const turn = (model: string, stopReason: string) => ({ type: "message", message: {
      role: "assistant", provider: "test", model, stopReason, content: [{ type: "text", text: "OK" }],
    }});
    writeFileSync(path + ".jsonl", [
      { type: "title", title: "" },
      { type: "session", cwd: join(dir, "wt", t.name), parentSession: session },
      { type: "session_init", task: t.task, context, isolated: true, agent: i ? "reviewer" : "task",
        parentToolCallId: current.call, perCallModel: true, perCallModelIdentity: model,
        perCallThinkingLevel: level, resolvedModel: current.selector },
      { type: "thinking_level_change", thinkingLevel: level },
      turn(model.slice(5), "stop"),
    ].map(x => JSON.stringify(x)).join("\n"));
    writeFileSync(path + ".patch", i ? "" : "diff --git a/Alpha b/Alpha\nnew file mode 100644\n--- /dev/null\n+++ b/Alpha\n@@ -0,0 +1 @@\n+Alpha\n");
  }
  writeFileSync(join(dir, "wt", "partial"), "preserve me");
  expect(() => reconcile(wf, dir)).toThrow(/workspace/);
  expect(readFileSync(join(dir, "wt", "partial"), "utf8")).toBe("preserve me");
  rmSync(join(dir, "wt", "partial"));
  expect(() => reconcile(wf, dir)).toThrow(/Alpha/);
  expect(wf.job("Audit").state).toBe("reported");
  expect(wf.job("Alpha").digest).toBeNull();
  expect(() => wf.build("Unsealed", ["Alpha"])).toThrow(/captured/);
  expect(() => wf.build("Report", ["Audit"])).toThrow();
  const alpha = wf.job("Alpha");
  const file = join(dir, "session", "Alpha.jsonl");
  const original = readFileSync(file, "utf8");
  const lines = original.split("\n");
  lines.splice(-1, 0, JSON.stringify({ type: "message", message: {
    role: "assistant", provider: "test", model: "switched", stopReason: "toolUse",
  }}));
  writeFileSync(file, lines.join("\n"));
  expect(() => sealResult(alpha)).toThrow(/route/);
  writeFileSync(file, original);
  const { digest } = sealResult(alpha);
  const patch = join(dir, "session", "Alpha.patch");
  const content = readFileSync(patch, "utf8");
  writeFileSync(patch, content.replace("+Alpha", "+replaced"));
  expect(() => reconcile(wf, dir)).toThrow(/digest changed/);
  expect(wf.job("Alpha").digest).toBeNull();
  writeFileSync(patch, content);
  reconcile(wf, dir);
  expect(wf.job("Alpha").digest).toBe(digest);
  writeFileSync(patch, content.replace("+Alpha", "+replaced"));
  expect(() => wf.build("Changed", ["Alpha"])).toThrow(/changed/);
});

test("all or none, including shared checkouts, duplicate ids and unfinished dependencies", () => {
  wf.plan("First", []);
  wf.plan("Next", ["First"]);
  expect(() => request({ tasks: [{ ...job("First"), isolated: false }] })).toThrow();
  expect(() => request(batch("First", "First"))).toThrow();
  expect(() => request(batch("First", "Next"))).toThrow();
  request(batch("First"));
  const linked = join(dir, "linked");
  git(root, ["worktree", "add", "--quiet", "--detach", linked, base]);
  const other = new Workflow(linked);
  try {
    expect(() =>
      admit(other, { file: session, id: "other", generation: "other" }, "b", batch("First")),
    ).toThrow();
  } finally {
    other.db.close();
  }
  expect(() => wf.bind("session", "wrong-generation", "call", 0, "First")).toThrow();
  wf.bind("session", "run", "call", 0, "First");
  expect(() => wf.bind("session", "run", "call", 0, "Second")).toThrow();
});

test("dirty checkout, unidentified artifacts and abandoned attempts fail closed", () => {
  wf.plan("First", []);
  writeFileSync(join(root, "user.txt"), "keep");
  expect(() => request(batch("First"))).toThrow();
  rmSync(join(root, "user.txt"));
  request(batch("First"));
  expect(() => wf.build("Trial", ["First"])).toThrow();
  capture("First", 0);
  const file = join(dir, "session/First-2.jsonl");
  const original = readFileSync(file, "utf8");
  for (const broken of [
    original.replace("call", "other"),
    original.replace("stop", "aborted"),
    original.replace("Change First", "wrong"),
  ]) {
    writeFileSync(file, broken);
    expect(() => wf.build("Trial", ["First"])).toThrow();
  }
  expect(() => wf.abandon("First", 2)).toThrow();
  wf.abandon("First", 1);
  expect(() => request(batch("First"), "new")).toThrow();
});

test("a claim cannot bind after a queued writer base changes", () => {
  wf.plan("Queue", []);
  request(batch("Queue"));
  const moved = git(root, ["commit-tree", git(root, ["write-tree"]), "-p", base, "-m", "advanced"]);
  git(root, ["update-ref", "refs/heads/main", moved, base]);
  expect(() => wf.bind("session", "run", "call", 0, "Queue")).toThrow();
  expect(wf.job("Queue").agent).toBeNull();
});

test("rejecting a speculative chain preserves independent patches but not stale verdicts", () => {
  const names = ["A", "B", "C"];
  for (const name of names) wf.plan(name, []);
  request(batch(...names));
  names.forEach(capture);
  const first = wf.build("First", ["A", "B"]);
  const second = wf.build("Second", ["C"], "First");
  expect(git(root, ["rev-parse", second + "^"])).toBe(first);
  const token = wf.beginCheck("Second").token;
  expect(() => wf.reject("First", first)).toThrow();
  wf.reject("Second", second);
  wf.reject("First", first);
  expect(() =>
    wf.record("Second", token, {
      commit: second,
      tree: git(root, ["rev-parse", second + "^{tree}"]),
      environment: "ci",
      mode: "local",
      argv: ["test"],
      exitCode: 0,
    }),
  ).toThrow();
  const file = join(dir, "session/B-2.patch");
  writeFileSync(file, readFileSync(file, "utf8").replace("+B", "+different"));
  expect(() => wf.build("Tampered", ["B"])).toThrow();
  const revised = wf.build("Revised", ["A", "C"]);
  expect(git(root, ["ls-tree", "--name-only", revised])).toBe("A\nC");
  expect(wf.train("Revised").receipt).toBeNull();
});

test("a moved target cannot be overwritten by an old green check", () => {
  wf.plan("Alpha", []);
  request(batch("Alpha"));
  capture("Alpha", 0);
  const rev = wf.build("One", ["Alpha"]);
  const proof = wf.record("One", wf.beginCheck("One").token, {
    commit: rev,
    tree: git(root, ["rev-parse", rev + "^{tree}"]),
    mode: "local",
    environment: "ci",
    argv: ["test"],
    exitCode: 0,
  });
  const other = git(root, ["commit-tree", git(root, ["write-tree"]), "-p", base, "-m", "other"]);
  git(root, ["update-ref", "refs/omp-delivery/accepted", other]);
  expect(() => wf.accept("One", rev, proof)).toThrow();
  expect(git(root, ["rev-parse", "refs/omp-delivery/accepted"])).toBe(other);
});

test("unmanaged execution, nested dispatch and replay without a fresh claim are denied", () => {
  const hooks: Record<string, Function> = {};
  delivery({
    on(name: string, f: Function) {
      hooks[name] = f;
    },
  } as Parameters<typeof delivery>[0]);
  const context = {
    cwd: root,
    agent: { kind: "main" },
    sessionManager: { getSessionId: () => "session", getSessionFile: () => session },
  };
  for (const toolName of ["bash", "eval", "write", "edit"])
    expect(hooks.tool_call({ toolName }, context).block).toBe(true);
  const reviewer = { ...context, agent: { kind: "sub", name: "reviewer" } };
  expect(hooks.tool_call({ toolName: "write" }, reviewer).block).toBe(true);
  expect(hooks.tool_call({ toolName: "read" }, reviewer)).toBeUndefined();
  const child = { ...context, agent: { kind: "sub" } };
  expect(hooks.tool_call({ toolName: "task" }, child).block).toBe(true);
  expect(
    hooks.before_subagent_spawn(
      { invocationKind: "task", parentToolCallId: "old", itemIndex: 0, spawnKey: "A" },
      context,
    ).block,
  ).toBe(true);
});
test("combined candidate reads exact artifacts without touching the checkout; evidence binds the train", () => {
  for (const name of ["Alpha", "Beta"]) wf.plan(name, []);
  request(batch("Alpha", "Beta"));
  capture("Alpha", 0);
  capture("Beta", 1);
  const rev = wf.build("Both", ["Alpha", "Beta"]);
  expect(git(root, ["ls-tree", "--name-only", rev])).toBe("Alpha\nBeta");
  expect(git(root, ["status", "--porcelain"])).toBe("");
  expect(git(root, ["rev-parse", "HEAD"])).toBe(base);
  expect(() => wf.accept("Both", rev, "ci")).toThrow();
  const receipt = {
    commit: rev,
    tree: git(root, ["rev-parse", rev + "^{tree}"]),
    environment: "ci",
    mode: "local",
    argv: ["test"],
    exitCode: 0,
  };
  const first = wf.beginCheck("Both");
  expect(() => wf.record("Both", first.token, { ...receipt, commit: base })).toThrow();
  expect(() => wf.record("Both", first.token, { ...receipt, exitCode: 1 })).toThrow();
  const old = wf.record("Both", first.token, receipt);
  const interrupted = wf.beginCheck("Both");
  expect(() => wf.accept("Both", rev, old)).toThrow();
  const newest = wf.beginCheck("Both");
  expect(() => wf.record("Both", interrupted.token, receipt)).toThrow();
  const proof = wf.record("Both", newest.token, { ...receipt, environment: "other" });
  expect(() => wf.accept("Both", rev, old)).toThrow();
  wf.accept("Both", rev, proof);
  wf.accept("Both", rev, proof);
  // Simulate process death after the CAS but before the SQLite commit.
  wf.db.run("UPDATE jobs SET state='candidate'");
  wf.accept("Both", rev, proof);
  expect(wf.job("Alpha").state).toBe("accepted");
  expect(() => wf.reject("Both", rev)).toThrow();
  expect(git(root, ["rev-parse", "refs/omp-delivery/accepted"])).toBe(rev);
  expect(git(root, ["rev-parse", "HEAD"])).toBe(base);
});
