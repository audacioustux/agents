import { setTimeout as delay } from "node:timers/promises";

// The ceiling includes active slots. A slot stays occupied through patch capture
// and teardown. A failure closes admission, not the other workers' workspaces.
export async function drain<T>(
  jobs: readonly T[], ceiling: () => number, run: (job: T) => Promise<void>,
  { signal, retries = 60, pause = () => delay(2000, undefined, { signal }) }:
    { signal?: AbortSignal; retries?: number; pause?: () => Promise<void> } = {},
) {
  const active = new Set<Promise<void>>();
  const errors: unknown[] = [];
  let next = 0, waits = 0;
  try {
    while (next < jobs.length && !errors.length) {
      signal?.throwIfAborted();
      const limit = ceiling();
      while (next < jobs.length && active.size < limit) {
        const task = run(jobs[next++]).catch(error => { errors.push(error); }).finally(() => active.delete(task));
        active.add(task);
      }
      if (active.size) {
        waits = 0;
        await Promise.race(active);
      } else {
        if (waits++ >= retries) throw Error("Resource headroom exhausted; rerun to resume planned jobs");
        await pause();
      }
    }
  } finally {
    await Promise.all(active);
  }
  if (errors.length) throw new AggregateError(errors, errors.join("\n"));
  signal?.throwIfAborted();
}
