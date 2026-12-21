import { afterEach, beforeEach, expect, test } from "bun:test";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

let root: string, repo: string, candidate: string, tree: string, other: string;
let env: NodeJS.ProcessEnv;

function git(...args: string[]) {
  return execFileSync("git", args, { cwd: repo, env, encoding: "utf8" }).trimEnd();
}

function check(...args: string[]) {
  const result = Bun.spawnSync([process.execPath, join(import.meta.dir, "check.ts"), ...args], {
    cwd: repo, env, stdout: "pipe", stderr: "pipe",
  });
  return { code: result.exitCode, out: result.stdout.toString(), err: result.stderr.toString() };
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "delivery fixture "));
  repo = join(root, "parent checkout");
  mkdirSync(repo);
  env = {
    HOME: root, TMPDIR: root, PATH: process.env.PATH, GIT_CONFIG_NOSYSTEM: "1",
    GIT_AUTHOR_NAME: "Test", GIT_COMMITTER_NAME: "Test",
    GIT_AUTHOR_EMAIL: "test@example.org", GIT_COMMITTER_EMAIL: "test@example.org",
  };
  git("init", "-q", "-b", "main");
  writeFileSync(join(repo, "input file"), "candidate");
  writeFileSync(join(repo, ".gitignore"), "build/\n");
  git("add", ".");
  git("commit", "-qm", "candidate");
  candidate = git("rev-parse", "HEAD");
  tree = git("rev-parse", "HEAD^{tree}");
  writeFileSync(join(repo, "input file"), "other");
  git("commit", "-qam", "other");
  other = git("rev-parse", "HEAD");
});

afterEach(() => rmSync(root, { recursive: true, force: true }));

test("checks only the detached candidate, preserves argv and leaves the parent's index and files alone", () => {
  const worktrees = git("worktree", "list", "--porcelain");
  writeFileSync(join(repo, "input file"), "staged");
  git("add", "input file");
  writeFileSync(join(repo, "input file"), "unstaged");
  writeFileSync(join(repo, "draft"), "untracked");
  const argv = ["sh", "-ec", `
    test "$(git rev-parse HEAD)" = "$1"
    test -z "$(git branch --show-current)"
    test "$(cat 'input file')" = candidate && test ! -f draft || exit 9
    mkdir build && echo generated > build/output
    printf 'output: %s\n' "$2"
    echo diagnostic >&2
  `, "check", candidate, "space ' * $HOME; false"];
  const result = check(candidate, "local", "linux test", "--", ...argv);
  expect(result.code).toBe(0);
  expect(JSON.parse(result.out)).toEqual({ commit: candidate, tree, mode: "local", environment: "linux test", argv, exitCode: 0 });
  expect(result.err).toContain("output: space ' * $HOME; false");
  expect(result.err).toContain("diagnostic");
  expect(git("worktree", "list", "--porcelain")).toBe(worktrees);
  expect(git("show", ":input file")).toBe("staged");
  expect(readFileSync(join(repo, "input file"), "utf8")).toBe("unstaged");
  expect(readFileSync(join(repo, "draft"), "utf8")).toBe("untracked");
});

test("inherited Git bindings cannot redirect the check to the caller's checkout", () => {
  env.GIT_DIR = join(repo, ".git");
  env.GIT_INDEX_FILE = join(repo, ".git", "index");
  env.GIT_WORK_TREE = repo;
  const result = check(candidate, "local", "ci", "--", "sh", "-c", 'test "$(git rev-parse HEAD)" = "$1"', "check", candidate);
  expect(result.code).toBe(0);
  expect(git("rev-parse", "HEAD")).toBe(other);
  expect(git("show", ":input file")).toBe("other");
});

test("refuses names, abbreviations, tag objects, trees and missing commits before executing", () => {
  git("tag", "-am", "tag", "v1", candidate);
  const marker = join(root, "ran");
  for (const ref of ["HEAD", candidate.slice(0, 12), git("rev-parse", "v1"), tree, "0".repeat(40)]) {
    expect(check(ref, "local", "ci", "--", "touch", marker).code).toBe(2);
  }
  expect(existsSync(marker)).toBe(false);
});

test("returns the failed command's exit and cleans up on failure or missing executable", () => {
  const worktrees = git("worktree", "list", "--porcelain");
  const failed = check(candidate, "local", "ci", "--", "sh", "-c", "exit 37");
  expect(failed.code).toBe(37);
  expect(JSON.parse(failed.out).exitCode).toBe(37);
  expect(check(candidate, "local", "ci", "--", join(root, "not present")).code).not.toBe(0);
  expect(git("worktree", "list", "--porcelain")).toBe(worktrees);
});

for (const change of ['git switch --quiet --detach "$2"', 'echo new > "input file"', "echo new > draft"]) {
  test(`does not attest or delete a changed checkout: ${change}`, () => {
    const path = join(root, "observed path");
    const result = check(candidate, "local", "ci", "--", "sh", "-ec", `pwd > "$1"; ${change}`, "check", path, other);
    expect(result.code).toBe(2);
    expect(result.out).toBe("");
    const retained = readFileSync(path, "utf8").trimEnd();
    expect(result.err).toContain(retained);
    expect(git("worktree", "list", "--porcelain")).toContain(`worktree ${retained}\n`);
    expect(git("rev-parse", "HEAD")).toBe(other);
  });
}

// A real Git checkout with remote's synthetic commit semantics, but no network
// or installed remote client in PATH. Only this fixture is allowed to run.
function offlineRemote(setup = "") {
  const snapshot = join(root, "remote snapshot");
  git("worktree", "add", "-q", "--detach", snapshot, candidate);
  git("-C", snapshot, "commit", "--allow-empty", "-qm", "synthetic snapshot");
  for (const bin of ["git", "sh"]) symlinkSync(Bun.which(bin)!, join(root, bin));
  env.PATH = root;
  env.SNAPSHOT = snapshot;
  env.OTHER = other;
  writeFileSync(join(root, "remote"), `#!/bin/sh
set -eu
[ "$1" = --commit ] && [ "$2" = --tracked-only ] || exit 91
shift 2
if [ "$1" = -- ]; then shift; fi
REMOTE_HEAD=$(git rev-parse HEAD)
export REMOTE_HEAD
cd "$SNAPSHOT"
echo 'project setup'
${setup}
exec "$@"
`, { mode: 0o755 });
}

test("remote checks the original HEAD and actual synthetic tree without losing command arguments", () => {
  offlineRemote();
  const argv = ["sh", "-ec", 'test "$(git rev-parse HEAD)" != "$REMOTE_HEAD"; echo "$1"', "check", "remote ; $arg"];
  const result = check(candidate, "remote", "builder-1", "--", ...argv);
  expect(result.code).toBe(0);
  expect(JSON.parse(result.out)).toEqual({ commit: candidate, tree, mode: "remote", environment: "builder-1", argv, exitCode: 0 });
  expect(result.err).toContain("project setup");
  expect(result.err).toContain("remote ; $arg");
});

for (const setup of ["exit 0", "unset REMOTE_HEAD", 'REMOTE_HEAD="$OTHER"', 'git switch -q --detach "$OTHER"', 'echo dirty > "input file"']) {
  test(`refuses remote success without a matching executed snapshot: ${setup}`, () => {
    offlineRemote(setup);
    const marker = join(root, "ran");
    const result = check(candidate, "remote", "ci", "--", "sh", "-c", 'echo ran > "$1"', "check", marker);
    expect(result.code).toBe(2);
    expect(existsSync(marker)).toBe(false);
  });
}

test("remote post-check rejects a command that changes the snapshot", () => {
  offlineRemote();
  const result = check(candidate, "remote", "ci", "--", "sh", "-ec", 'echo changed > "input file"');
  expect(result.code).toBe(2);
});
