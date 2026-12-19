import { expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { WorkerLifetime } from "./worker";

function fixture() {
  const root = mkdtempSync(join(tmpdir(), "delivery-worker-"));
  const dir = join(root, "workspace");
  mkdirSync(dir);
  writeFileSync(join(dir, "patch"), "work");
  const workspace = {
    dir,
    async cleanup() { rmSync(dir, { recursive: true }); },
    async retain() {
      const saved = join(root, "preserved");
      renameSync(dir, saved);
      return { dir: saved, sidecarOk: true };
    },
  };
  return { root, workspace };
}

test("dispatch rejection joins late disposal and shares teardown with the SDK", async () => {
  const { root, workspace } = fixture();
  try {
    const lifetime = new WorkerLifetime();
    const disposal = Promise.withResolvers<void>();
    lifetime.deferred = disposal.promise;
    const owned = lifetime.own(workspace, workspace.cleanup);
    const failure = Promise.reject(Error("dispatch failed")).finally(() => lifetime.finish());
    await Promise.resolve();
    expect(existsSync(workspace.dir)).toBe(true);
    const sdk = disposal.promise.then(owned.cleanup);
    disposal.resolve();
    await expect(failure).rejects.toThrow("dispatch failed");
    expect(existsSync(workspace.dir)).toBe(false);
    await sdk;
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test("deferred teardown errors reach the owner, but retained work is never removed", async () => {
  const { root, workspace } = fixture();
  try {
    const lifetime = new WorkerLifetime();
    lifetime.deferred = Promise.resolve();
    const owned = lifetime.own(workspace, async () => { throw Error("busy mount"); });
    await expect(owned.cleanup()).rejects.toThrow("busy mount");
    await expect(lifetime.finish()).rejects.toThrow("busy mount");
    const saved = await owned.retain();
    await lifetime.finish();
    expect(await Bun.file(join(saved.dir, "patch")).text()).toBe("work");
  } finally { rmSync(root, { recursive: true, force: true }); }
});
