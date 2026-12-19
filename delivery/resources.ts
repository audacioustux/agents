import { lstatSync, readFileSync, readdirSync, realpathSync, statfsSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join } from "node:path";

const MiB = 1024 ** 2;

function counter(text: string) {
  const value = Number(text);
  if (!/^\d+$/.test(text) || !Number.isSafeInteger(value)) throw Error("Invalid resource counter");
  return value;
}

// The root parameter lets the same reader handle a snapshot of procfs and cgroupfs.
export function linuxCapacity(root: string, requested: number, diskBytes: number, cpus: number, reflected = 0): number {
  if (![requested, diskBytes, cpus].every(Number.isFinite) || requested < 1) return 0;
  try {
    const read = (path: string) => readFileSync(join(root, path), "utf8").trim();
    const available = /^MemAvailable:\s+(\d+) kB$/m.exec(read("proc/meminfo"));
    const load = /^(\d+\.\d+)\s/.exec(read("proc/loadavg"));
    const group = /^0::(\/.*)$/m.exec(read("proc/self/cgroup"))?.[1];
    if (!available || !load || !group || group.split("/").includes("..")) return 0;
    let memory = counter(available[1]) * 1024;
    let cores = cpus;
    const mount = "sys/fs/cgroup";
    const controllers = read(`${mount}/cgroup.controllers`).split(" ");
    if (!controllers.includes("cpu") || !controllers.includes("memory")) return 0;
    // Only the real hierarchy root lacks limits. A namespace may expose a limited
    // subtree as /, in which case its cgroup.type and limits are present too.
    const limitedRoot = readdirSync(join(root, mount)).includes("cgroup.type");
    for (let dir = join(mount, group); ; dir = dirname(dir)) {
      if (dir === mount && !limitedRoot) break;
      const current = counter(read(`${dir}/memory.current`));
      for (const name of ["memory.max", "memory.high"]) {
        const limit = read(`${dir}/${name}`);
        if (limit !== "max") memory = Math.min(memory, counter(limit) - current);
      }
      const cpu = /^(max|\d+) (\d+)$/.exec(read(`${dir}/cpu.max`));
      if (!cpu || !counter(cpu[2])) return 0;
      if (cpu[1] !== "max") cores = Math.min(cores, counter(cpu[1]) / Number(cpu[2]));
      if (dir === mount) break;
    }

    // Measured per writer: 96 MiB RAM, 128 MiB disk. Pad both and leave
    // 1 GiB RAM and 2 GiB disk unused. Four slots per idle CPU: full up to
    // a 1-minute load of cpus - 4, none once load reaches the CPU count.
    const slots = Math.min(
      requested, 16, 2 * cores, 4 * (cpus - Number(load[1])),
      // Workers past startup are already charged to both free-space counters.
      reflected + (memory / MiB - 1024) / 128,
      reflected + (diskBytes / MiB - 2048) / 192,
    );
    return Math.max(0, Math.floor(slots));
  } catch {
    return 0;
  }
}

// A point-in-time ceiling for the caller's batch, not a reservation.
export function capacity(workspaceRoot: string, requested: number, reflected = 0): number {
  try {
    const { bavail, bsize } = statfsSync(workspaceRoot);
    return linuxCapacity("/", requested, bavail * bsize, availableParallelism(), reflected);
  } catch {
    return 0;
  }
}

// The caller designates a dedicated clone. Never configure a shared Git directory.
export function enableCache(repo: string): boolean {
  if (process.env.GIT_DIR || process.env.GIT_WORK_TREE || process.env.GIT_COMMON_DIR ||
      process.env.GIT_INDEX_FILE || process.env.GIT_CONFIG) return false;
  try {
    const root = realpathSync(repo);
    const dir = join(root, ".git");
    if (!lstatSync(dir).isDirectory() || readdirSync(dir).includes("worktrees")) return false;
    const git = (...args: string[]) => Bun.spawnSync(["git", ...args], { cwd: root });
    const paths = git("rev-parse", "--path-format=absolute", "--show-toplevel", "--git-common-dir");
    if (paths.exitCode !== 0 || paths.stdout.toString() !== `${root}\n${dir}\n`) return false;
    const key = "core.untrackedCache";
    const setting = git("config", "--bool", "--get", key);
    if (setting.exitCode !== 1) return setting.exitCode === 0 && setting.stdout.toString() === "true\n";
    if (git("update-index", "--test-untracked-cache").exitCode !== 0) return false;
    return git("config", "--local", key, "true").exitCode === 0;
  } catch {
    return false;
  }
}
