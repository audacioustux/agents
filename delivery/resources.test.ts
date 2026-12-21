import { afterEach, beforeEach, expect, test } from "bun:test";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { capacity, linuxCapacity } from "./resources";

const MiB = 1024 ** 2;
let root: string;
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "delivery resources "));
});
afterEach(() => rmSync(root, { force: true, recursive: true }));

function file(path: string, value: string | number) {
  const target = join(root, path);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, `${value}\n`);
}

const parent = "sys/fs/cgroup/user.slice";
function laptop() {
  file("proc/meminfo", "MemAvailable:    5242880 kB");
  file("proc/loadavg", "1.50 1.00 0.90 1/100 200");
  file("proc/self/cgroup", "0::/user.slice/session.scope");
  file("sys/fs/cgroup/cgroup.controllers", "cpu io memory pids");
  for (const dir of [parent, `${parent}/session.scope`]) {
    file(`${dir}/memory.max`, "max");
    file(`${dir}/memory.high`, "max");
    file(`${dir}/memory.current`, 512 * MiB);
    file(`${dir}/cpu.max`, "max 100000");
  }
}

const slots = (requested = 30, diskMiB = 16384) => linuxCapacity(root, requested, diskMiB * MiB, 8);

test("an unlimited leaf cannot spend a parent's sibling usage or exceed its CPU quota", () => {
  laptop();
  expect(slots()).toBe(16);
  expect(slots(3.9)).toBe(3);
  file(`${parent}/cpu.max`, "250000 100000");
  expect(slots()).toBe(5);
  file(`${parent}/memory.max`, 9216 * MiB);
  file(`${parent}/memory.current`, 7808 * MiB);
  expect(slots()).toBe(3);
  file(`${parent}/memory.high`, 8192 * MiB);
  expect(slots()).toBe(0);
});

test("free RAM and disk admit additional workers without relaxing total ceilings", () => {
  laptop();
  const ceiling = (limit = 8) => linuxCapacity(root, limit, (2048 + 2 * 192) * MiB, 8, 4);
  expect(ceiling()).toBe(6);
  file(`${parent}/memory.high`, (512 + 1024 + 128) * MiB);
  expect(ceiling()).toBe(5);
  expect(ceiling(4)).toBe(4);
  file(`${parent}/memory.high`, (512 + 1024 + 127) * MiB);
  expect(ceiling()).toBe(4);
  file(`${parent}/cpu.max`, "150000 100000");
  expect(ceiling()).toBe(3);
  file("proc/loadavg", "8.00 7.00 6.00 10/100 300");
  expect(ceiling()).toBe(0);
});

test("host pressure, disk reserve and saturated load each veto otherwise healthy limits", () => {
  laptop();
  expect(slots(16, 2048 + 191)).toBe(0);
  expect(slots(16, 2048 + 192)).toBe(1);
  file("proc/meminfo", "MemAvailable: 1179648 kB");
  expect(slots()).toBe(1);
  file("proc/loadavg", "8.01 7.00 6.00 10/100 300");
  expect(slots()).toBe(0);
});

test("a namespaced mount root can itself be limited; unreadable or corrupt limits are not unlimited", () => {
  laptop();
  file("sys/fs/cgroup/cgroup.type", "domain");
  expect(slots()).toBe(0);
  file("sys/fs/cgroup/memory.max", 2048 * MiB);
  file("sys/fs/cgroup/memory.high", "max");
  file("sys/fs/cgroup/memory.current", 768 * MiB);
  file("sys/fs/cgroup/cpu.max", "max 100000");
  expect(slots()).toBe(2);
  file(`${parent}/memory.max`, "9000000000 bytes");
  expect(slots()).toBe(0);
  file(`${parent}/memory.max`, "max");
  rmSync(join(root, parent, "cpu.max"));
  expect(slots()).toBe(0);
  expect(capacity(join(root, "missing"), 16)).toBe(0);
});

function cacheFixture() {
  const repo = join(root, "clone");
  const env = { HOME: root, PATH: process.env.PATH, GIT_CONFIG_NOSYSTEM: "1" };
  const git = (...args: string[]) => execFileSync("git", args, { cwd: repo, env, encoding: "utf8" }).trim();
  mkdirSync(repo);
  git("init", "-q");
  const enable = (cwd = repo) => execFileSync(process.execPath, ["-e",
    `import { enableCache } from ${JSON.stringify(join(import.meta.dir, "resources.ts"))}; console.log(enableCache(process.cwd()))`,
  ], { cwd, env, encoding: "utf8" }).trim();
  return { repo, git, enable };
}

test("cache stays local and status still discovers new files after warming the index", () => {
  const { repo, git, enable } = cacheFixture();
  expect(enable()).toBe("true");
  expect(git("config", "--local", "--get", "core.untrackedCache")).toBe("true");
  git("status", "--porcelain");
  writeFileSync(join(repo, "new"), "untracked");
  expect(git("status", "--porcelain")).toBe("?? new");
}, 30_000); // Git's probe sleeps between mtime observations: about six seconds.

test("cache respects opt-out and never changes configuration shared by linked worktrees", () => {
  const { git, enable } = cacheFixture();
  git("config", "core.untrackedCache", "off");
  expect(enable()).toBe("false");
  expect(git("config", "--get", "core.untrackedCache")).toBe("off");
  git("config", "--unset", "core.untrackedCache");
  git("-c", "user.name=Test", "-c", "user.email=test@example.org", "commit", "-qm", "base", "--allow-empty");
  const linked = join(root, "linked");
  git("worktree", "add", "-q", "--detach", linked);
  expect(enable(linked)).toBe("false");
  expect(enable()).toBe("false");
  expect(git("config", "--local", "--list")).not.toContain("core.untrackedcache");
});
