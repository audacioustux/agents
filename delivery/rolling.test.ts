import { expect, test } from "bun:test";
import { drain } from "./rolling";

test("refills a free slot before the straggler finishes, respecting a falling ceiling", async () => {
  const slow = Promise.withResolvers<void>();
  const ready = Promise.withResolvers<void>();
  const starts: number[] = [];
  let ceiling = 2;
  const run = drain([1, 2, 3, 4], reflected => {
    if (ceiling === 1) ready.resolve();
    return Math.min(ceiling, starts.length ? reflected + 1 : 2);
  }, async (n, started) => {
    starts.push(n);
    started();
    if (n === 1) await slow.promise;
    if (n === 3) ceiling = 1;
  });
  await ready.promise;
  expect(starts).toEqual([1, 2, 3]);
  slow.resolve();
  await run;
  expect(starts).toEqual([1, 2, 3, 4]);
});

test("a quick completion cannot spend another worker's startup headroom", async () => {
  const launch = Promise.withResolvers<void>();
  const firstWave = Promise.withResolvers<void>();
  const starts: number[] = [];
  let probes = 0;
  const run = drain([1, 2, 3, 4], reflected => {
    if (++probes === 2) firstWave.resolve();
    // Two slots initially, then one free in addition to any measured workers.
    return probes === 1 ? 2 : 1 + reflected;
  }, async (n, ready) => {
    starts.push(n);
    if (n === 1) await launch.promise;
    ready();
    ready(); // SDK progress repeats on every turn.
  });
  await firstWave.promise;
  expect(starts).toEqual([1, 2]);
  launch.resolve();
  await run;
  expect(starts).toEqual([1, 2, 3, 4]);
});

test("a fatal failure stops new admission and waits for sibling cleanup", async () => {
  const events: number[] = [];
  const cleanup = Promise.withResolvers<void>();
  const run = drain([1, 2, 3], () => 2, async n => {
    if (n === 1) throw Error("retained workspace");
    await cleanup.promise;
    events.push(n);
  });
  await Promise.resolve();
  cleanup.resolve();
  await expect(run).rejects.toThrow(/retained/);
  expect(events).toEqual([2]);
});

test("pressure can clear without a restart; sustained pressure leaves work unstarted", async () => {
  const events: number[] = [];
  let probes = 0;
  const dispatch = async (n: number) => { events.push(n); };
  await drain([1], () => ++probes > 1 ? 1 : 0, dispatch, { pause: async () => {}, retries: 1 });
  await expect(drain([2], () => 0, dispatch, { retries: 0 })).rejects.toThrow(/headroom/);
  expect(events).toEqual([1]);
});
