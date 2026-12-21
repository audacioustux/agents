#!/usr/bin/env bun
import { realpathSync } from "node:fs";
import { join } from "node:path";
import { Workflow, git } from "./workflow";
import { runCheck } from "./check";

const usage = `From a clean repository, run bun /path/to/delivery/cli.ts COMMAND:
  plan JOB [NEEDS...]                   reserve an id at HEAD; e.g. plan Cart
  start [--resume SESSION.jsonl]         launch the managed OMP session
  run JOBS.json|- [1..16]                run isolated workers; repeat the same input to recover
    printf '%s\\n' '[{"name":"Cart","kind":"write","task":"Reject negative quantities in cart.ts"}]' | omp-delivery run - 4
    Kinds: write, research, review. All see the starting revision, not sibling patches.
  status                                 inspect claims, candidate refs and checks
  abandon JOB ATTEMPT                    retire an inactive attempt; e.g. abandon Cart 1
  build TRAIN [--after PRIOR] JOB...     stage reviewed patches; e.g. build Release Cart
  reject TRAIN SHA                       retire a candidate and release its patches
  check TRAIN local|remote ENV -- CMD... check Release local bun-1.4 -- bun test cart.test.ts
  accept TRAIN SHA RECEIPT               accept a checked candidate on a private ref only`;

function start(root: string, args: string[]) {
  if (args.length && (args.length !== 2 || args[0] !== "--resume" || !args[1].endsWith(".jsonl")))
    throw Error(usage);
  const child = Bun.spawn(
    [
      "omp",
      "--no-extensions",
      "--config",
      join(import.meta.dir, "managed.yml"),
      "-e",
      join(import.meta.dir, "extension.ts"),
      "--tools",
      "read,grep,glob,task,wait,edit,write,todo,ask",
      ...args,
    ],
    {
      cwd: root,
      env: { ...process.env, OMP_DELIVERY_ROOT: root },
      stdin: "inherit",
      stdout: "inherit",
      stderr: "inherit",
    },
  );
  return child.exited;
}

async function main([command, ...args]: string[]) {
  if (!command || args[0] === "--help" || command === "--help") {
    console.log(usage);
    return 0;
  }
  const root = realpathSync(git(process.cwd(), ["rev-parse", "--show-toplevel"]));
  if (command === "start") return start(root, args);
  const wf = new Workflow(root, command === "status");
  const [id, arg, env, separator, ...argv] = args;
  try {
    switch (command) {
      case "run":
        if (!id || args.length > 2) throw Error(usage);
        await (await import("./scheduler")).schedule(wf, id, Number(arg ?? 16));
        return 0;
      case "status":
        console.log(
          JSON.stringify(
            {
              head: wf.head(),
              refs: git(root, ["for-each-ref", "--format=%(refname) %(objectname)", "refs/omp-delivery"]),
              jobs: wf.db
                .query(
                  "SELECT name,state,attempt,needs,base,session,file,call,item,agent,digest,train FROM jobs",
                )
                .all(),
              scheduled: wf.db.query("SELECT 1 FROM sqlite_master WHERE type='table' AND name='scheduled'").get()
                ? wf.db.query("SELECT name,kind,selector,wave,answer FROM scheduled").all() : [],
              rateLimits: wf.db.query("SELECT 1 FROM sqlite_master WHERE type='table' AND name='rate_limits'").get()
                ? wf.db.query("SELECT * FROM rate_limits WHERE retry_at>?").all(Date.now()) : [],
              trains: wf.db.query("SELECT * FROM trains").all(),
            },
            null,
            2,
          ),
        );
        return 0;
      case "plan":
        if (!id) throw Error(usage);
        wf.plan(id, args.slice(1));
        break;
      case "abandon":
        if (args.length !== 2) throw Error(usage);
        wf.abandon(id, Number(arg));
        break;
      case "build":
        if (!arg) throw Error(usage);
        console.log(arg === "--after" ? wf.build(id, args.slice(3), env) : wf.build(id, args.slice(1)));
        return 0;
      case "reject":
        if (args.length !== 2) throw Error(usage);
        wf.reject(id, arg);
        break;
      case "check": {
        if ((arg !== "local" && arg !== "remote") || !env || separator !== "--" || !argv.length)
          throw Error(usage);
        const { revision, token } = wf.beginCheck(id);
        const result = await runCheck(root, revision, arg, env, argv);
        const receipt = result.exitCode === 0 ? wf.record(id, token, result) : undefined;
        console.log(JSON.stringify({ ...result, receipt }));
        return result.exitCode;
      }
      case "accept":
        if (args.length !== 3) throw Error(usage);
        wf.accept(id, arg, env);
        break;
      default:
        throw Error(usage);
    }
    console.log(JSON.stringify({ command, id }));
    return 0;
  } finally {
    wf.db.close();
  }
}
try {
  process.exitCode = await main(Bun.argv.slice(2));
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 2;
}
