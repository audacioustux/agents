import { discoverAuthStorage, ModelRegistry, SessionManager, Settings } from "@oh-my-pi/pi-coding-agent";
import { getBundledAgent } from "@oh-my-pi/pi-coding-agent/task/agents";
import { resolveModelOverride } from "@oh-my-pi/pi-coding-agent/config/model-resolver";
import { cfgTaskDisabledAgents, cfgTaskMaxConcurrency, taskEffortCeiling } from "@oh-my-pi/pi-coding-agent/task/settings";
import { CostGate } from "@oh-my-pi/pi-coding-agent/session/cost-gate";
import { assertPerCallModelApproved } from "@oh-my-pi/pi-coding-agent/task/model-approval";
import { assertModelFitsTaskEffortCeiling, clampThinkingLevelToCeiling, effortCeilingFor } from "@oh-my-pi/pi-coding-agent/thinking/levels";
import { type IsolationWorkspace, nativeWorkspace, prepareIsolationContext, runIsolatedSubprocess } from "@oh-my-pi/pi-coding-agent/task/isolation-runner";
import { taskIsolationBaseDir } from "@oh-my-pi/pi-coding-agent/task/worktree";
import { existsSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { agents, context, git } from "./workflow";

// Bundled agents assume tools and reporting protocols (shell, yield) that
// the managed worker deliberately lacks. The operator owns the output format.
const instructions = {
  write: "Implement only the requested changes. Report the files changed and any checks not run.",
  research: "Answer from the checked-out sources. Return only the requested fields, with no extra context when an exact answer is requested.",
  review: "Review independently against the stated requirements. Use concrete evidence and counterexamples. Follow the requested response format exactly; do not append another review or summary.",
};

// OMP may schedule cleanup asynchronously after session disposal, even when
// dispatch throws. Join the same close operation on both paths. A retained
// workspace belongs to the operator and must never be closed here.
export class WorkerLifetime {
  deferred?: Promise<void>;
  #close?: () => Promise<void>;

  own(workspace: IsolationWorkspace, close: () => Promise<void>): IsolationWorkspace {
    let closing: Promise<void> | undefined;
    const cleanup = () => closing ??= close();
    this.#close = cleanup;
    return { ...workspace, cleanup, retain: () => {
      this.#close = undefined;
      return workspace.retain();
    } };
  }

  async finish() {
    await this.deferred;
    await this.#close?.();
  }
}

export async function operatorSettings(repo: string) {
  const operator = (await Settings.loadReadOnly({ cwd: repo })).grantAuthority();
  const settings = operator.overlay({
    "task.workerThreads": 0, "task.maxRecursionDepth": 1, "task.completionProbe": false,
    "task.agentAdvisor": { task: "off", scout: "off", reviewer: "off" },
    "task.perCallModel": "on", "retry.modelFallback": false, "retry.waitForUsageReset": false,
    "retry.maxRetries": 1, "retry.maxDelayMs": 10_000,
  });
  return {
    settings,
    maxConcurrency: cfgTaskMaxConcurrency.get(settings) || Infinity,
    costGate: new CostGate(settings, 0, message => console.error(message)),
  };
}

export async function workers(repo: string, wave: string, settings: Settings, costGate: CostGate, signal: AbortSignal) {
  const isolation = await prepareIsolationContext(repo);
  const parent = SessionManager.create(repo, wave);
  const file = parent.getSessionFile()!;
  const id = parent.getSessionId();
  const artifactsDir = file.slice(0, -6);
  mkdirSync(artifactsDir);
  await parent.ensureOnDisk();
  await parent.close();
  const auth = await discoverAuthStorage(undefined, { settings, cwd: repo });
  try {
    const modelRegistry = new ModelRegistry(auth, undefined, { settings });
    await modelRegistry.refresh("offline");
    const open = nativeWorkspace(undefined);
    const slots = new Set<string>();
    return {
      file, id, close: () => auth.close(),
      async preflight(kind: keyof typeof agents, selector: string) {
        const agentName = agents[kind];
        if (cfgTaskDisabledAgents.get(settings).includes(agentName) || !getBundledAgent(agentName))
          throw Error(`Unavailable worker: ${agentName}`);
        const { model, thinkingLevel, explicitThinkingLevel } = resolveModelOverride(
          [selector], modelRegistry, settings, { exactOnly: true },
        );
        if (!model || !explicitThinkingLevel || !thinkingLevel || thinkingLevel === "auto")
          throw Error(`Unavailable worker route: ${selector}`);
        assertPerCallModelApproved(model, { settings, agentName }, modelRegistry);
        const ceiling = taskEffortCeiling(settings);
        assertModelFitsTaskEffortCeiling(model, ceiling);
        const level = clampThinkingLevelToCeiling(model, thinkingLevel, effortCeilingFor(ceiling, model));
        if (`${model.provider}/${model.id}:${level}` !== selector)
          throw Error(`Unavailable or capped effort: ${selector}`);
        if (!await modelRegistry.getApiKey(model, id, { signal })) throw Error(`Missing credentials: ${selector}`);
      },
      async run<T>(name: string, kind: keyof typeof agents, task: string, selector: string, call: string, base: string,
        started: () => void, seal: () => T) {
        const slot = taskIsolationBaseDir(repo, name);
        // The SDK clears its deterministic slot on open. Never reuse a slot,
        // even on a hash collision, or let it escape this private run.
        if (dirname(slot) !== join(wave, "wt") || slots.has(slot) || existsSync(slot))
          throw Error(`Unexpected isolation slot: ${slot}`);
        slots.add(slot);
        const definition = getBundledAgent(agents[kind]);
        if (!definition) throw Error(`Missing bundled agent: ${kind}`);
        const tools = ["read", "grep", "glob"];
        if (kind === "write") tools.push("edit", "write");
        const agent = { ...definition, tools, systemPrompt: instructions[kind], spawns: [], memory: false,
          advisor: false, prewalk: false, output: undefined };
        let succeeded = false;
        let sealed: T | undefined;
        const lifetime = new WorkerLifetime();
        const result = await runIsolatedSubprocess({
          context: isolation, agentId: name, artifactsDir, mergeMode: "patch",
          buildFailureResult(error): never { throw error; },
          onSubprocessResult(outcome) { succeeded = outcome.exitCode === 0 && !outcome.error; },
          async openWorkspace(root, key) {
            const workspace = await open(root, key);
            if (git(workspace.dir, ["rev-parse", "HEAD"]) !== base) {
              await workspace.retain();
              throw Error(`Stale isolated checkout: ${name}`);
            }
            return lifetime.own(workspace, async () => {
              if (!succeeded && git(workspace.dir, ["--no-optional-locks", "status", "--porcelain"])) {
                const retained = await workspace.retain();
                throw Error(`Preserved interrupted changes in ${retained.dir}`);
              }
              if (succeeded) {
                try { sealed = seal(); } catch (error) {
                  const retained = await workspace.retain();
                  throw Error(`${error}; preserved workspace in ${retained.dir}`);
                }
              }
              await workspace.cleanup();
              if (existsSync(slot)) throw Error(`Inspect retained workspace: ${slot}`);
            });
          },
          baseOptions: {
            cwd: repo, agent, id: name, task, index: 0, context, settings, modelRegistry, costGate,
            sessionFile: file, artifactsDir, parentToolCallId: call, keepAlive: false,
            perCallModelGrants: { settings, agentName: agent.name }, modelOverride: selector,
            pinnedModel: true, callerSelectedModel: true, maxRuntimeMs: 30 * 60_000, signal,
            enableIrc: false, enableMCP: false, enableLsp: false, restrictToolNames: true,
            noContextFiles: true, rules: [], skills: [], promptTemplates: [],
            onProgress({ requests }) { if (requests > 0) started(); },
            onCleanupDeferred(done) { lifetime.deferred = done; },
          },
        }).finally(() => lifetime.finish());
        if (result.exitCode === 0 && result.error) throw Error(result.error);
        if (result.exitCode !== 0) {
          if (!existsSync(join(artifactsDir, `${name}.jsonl`)))
            throw Error(`${name} stopped before transcript creation: ${result.error ?? "inspect delivery status"}`);
          // Once capped, stop admission and preserve the worker's own diagnostic.
          if (result.error && costGate.check()) throw Error(`${name}: ${result.error} Inspect delivery status.`);
        }
        return sealed;
      },
    };
  } catch (error) {
    auth.close();
    throw error;
  }
}
