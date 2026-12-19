#!/usr/bin/env bun
import { execFileSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, realpathSync, rmdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, sep } from "node:path";

const usage = `Usage: bun check.ts <candidate-commit> <local|remote> <environment-id> -- <argv...>
Example: bun check.ts "$(git rev-parse HEAD)" local linux-x64 -- bun test`;

type Check = {
  commit: string;
  tree: string;
  mode: "local" | "remote";
  environment: string;
  argv: string[];
};

// remote creates a synthetic commit, exporting the source SHA as REMOTE_HEAD
// only for an exact tree. Check both identities after the project's prologue.
const remoteCheck = `
commit=$1 tree=$2 token=$3
shift 3
refuse() { echo "check: remote snapshot does not match $commit" >&2; exit 2; }
[ "\${REMOTE_HEAD-}" = "$commit" ] || refuse
snapshot=$(git rev-parse --verify HEAD) || refuse
verify() {
  [ "$(git rev-parse --verify HEAD)" = "$snapshot" ] || refuse
  observed=$(git rev-parse --verify 'HEAD^{tree}') || refuse
  [ "$observed" = "$tree" ] || refuse
  changes=$(git status --porcelain --untracked-files=normal --ignore-submodules=none) || refuse
  [ -z "$changes" ] || refuse
}
verify
code=0
(exec "$@") >&2 || code=$?
verify
[ "$code" = 0 ] || exit "$code"
printf '\\n%s %s %s\\n' "$token" "$REMOTE_HEAD" "$observed"
`;

async function execute(cwd: string, env: NodeJS.ProcessEnv, { mode, commit, tree, argv }: Check) {
  const token = mode === "remote" ? crypto.randomUUID() : "";
  const command = token
    ? ["remote", "--commit", "--tracked-only", "--", "sh", "-c", remoteCheck, "check", commit, tree, token, ...argv]
    : argv;
  const child = Bun.spawn(command, {
    cwd, env, stdin: "ignore", stdout: token ? "pipe" : 2, stderr: "inherit",
  });
  const signals = ["SIGINT", "SIGTERM", "SIGHUP"] as const;
  let interrupted = false;
  function cancel(signal: NodeJS.Signals) {
    interrupted = true;
    child.kill(signal);
  }
  if (import.meta.main) for (const signal of signals) process.on(signal, cancel);
  try {
    // A successful prologue can exit without ever running our command. Keep
    // just the expected trailer while forwarding any setup output as it arrives.
    const proof = `\n${token} ${commit} ${tree}\n`;
    let tail = "";
    if (child.stdout instanceof ReadableStream) {
      const decoder = new TextDecoder();
      for await (const chunk of child.stdout) {
        if (!process.stderr.write(chunk)) await once(process.stderr, "drain");
        tail = (tail + decoder.decode(chunk.subarray(-proof.length))).slice(-proof.length);
      }
    }
    const code = await child.exited;
    if (interrupted && code === 0) return 130;
    if (token && code === 0 && tail !== proof) throw new Error("Remote did not confirm the executed snapshot");
    return code;
  } finally {
    if (import.meta.main) for (const signal of signals) process.off(signal, cancel);
  }
}

export async function runCheck(
  repo: string,
  candidate: string,
  mode: "local" | "remote",
  environment: string,
  argv: string[],
): Promise<Check & { exitCode: number; [key: string]: unknown }> {
  if ((mode !== "local" && mode !== "remote") || !environment.trim() || !argv[0]) throw new Error(usage);
  if (!/^(?:[a-f0-9]{40}|[a-f0-9]{64})$/i.test(candidate)) throw new Error("Provide a full commit SHA, not a ref or abbreviation");

  // A caller inside a Git hook can otherwise redirect even git -C to its index.
  const env = { ...process.env };
  const bindings = execFileSync("git", ["rev-parse", "--local-env-vars"], { cwd: repo, encoding: "utf8" });
  for (const key of bindings.trimEnd().split("\n")) delete env[key];
  delete env.REMOTE_HEAD;
  env.GIT_NO_REPLACE_OBJECTS = "1";
  function git(cwd: string, ...args: string[]) {
    return execFileSync("git", ["-c", "core.hooksPath=/dev/null", "-c", "core.sparseCheckout=false", ...args], {
      cwd, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"],
    }).replace(/\n$/, "");
  }

  const commit = git(repo, "rev-parse", "--verify", "--end-of-options", `${candidate}^{commit}`);
  if (commit !== candidate.toLowerCase()) throw new Error("Provide the commit's own full SHA");
  const tree = git(repo, "rev-parse", "--verify", `${commit}^{tree}`);
  const top = git(repo, "rev-parse", "--show-toplevel");
  const tmp = realpathSync(tmpdir());
  if (tmp === top || tmp.startsWith(top + sep)) throw new Error("Set TMPDIR outside the source checkout");
  const dir = mkdtempSync(join(tmp, "delivery-check-"));
  // Without an origin URL, remote selects the project by directory name.
  const cwd = join(dir, basename(top));
  function verify() {
    const status = git(cwd, "status", "--porcelain=v2", "--branch", "--untracked-files=normal", "--ignore-submodules=none");
    if (status !== `# branch.oid ${commit}\n# branch.head (detached)` || git(cwd, "rev-parse", "--verify", "HEAD^{tree}") !== tree) {
      throw new Error(`Candidate checkout changed; retained ${cwd} for inspection`);
    }
  }

  try {
    git(repo, "worktree", "add", "--quiet", "--detach", "--", cwd, commit);
    verify();
    try {
      const check = { commit, tree, mode, environment, argv: [...argv] };
      env.PWD = cwd;
      const exitCode = await execute(cwd, env, check);
      return { ...check, exitCode };
    } finally {
      verify();
      git(repo, "worktree", "remove", "--", cwd);
    }
  } finally {
    if (!existsSync(cwd)) rmdirSync(dir);
  }
}

if (import.meta.main) {
  const [candidate, mode, environment, separator, ...argv] = Bun.argv.slice(2);
  if (candidate === "--help" || candidate === "-h") {
    console.log(usage);
  } else {
    try {
      if (!candidate || (mode !== "local" && mode !== "remote") || !environment || separator !== "--") throw new Error(usage);
      const result = await runCheck(process.cwd(), candidate, mode, environment, argv);
      console.log(JSON.stringify(result));
      process.exitCode = result.exitCode;
    } catch (error) {
      console.error(`check: ${error instanceof Error ? error.message : error}`);
      process.exitCode = 2;
    }
  }
}
