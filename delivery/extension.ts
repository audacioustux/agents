import type { ExtensionAPI } from "@oh-my-pi/pi-coding-agent";
import { randomUUID } from "node:crypto";
import { Workflow, admit } from "./workflow";
import { batchFor } from "./scheduler";

// Explicitly loaded by the delivery launcher. A generation cannot bind old claims.
export default function delivery(pi: ExtensionAPI) {
  const generation = randomUUID();
  let workflow: Workflow | undefined;
  const readOnly = ["read", "glob", "grep", "wait", "todo", "ask", "yield"];
  const denied = (reason: string) => ({ block: true, reason });
  pi.on("tool_call", (event, ctx) => {
    const name = event.toolName;
    if (readOnly.includes(name)) {
      if (process.env.OMP_DELIVERY_WAVE && ctx.agent.kind === "main" && name !== "wait")
        return denied("Only dispatch and wait are allowed; never perform a worker assignment inline");
      return;
    }
    if (ctx.agent.kind === "sub") {
      if ((name === "edit" || name === "write") && ctx.agent.name === "task") return;
      return denied(`Managed workers cannot run ${name}`);
    }
    if (name !== "task") return denied(`Managed coordinator cannot run ${name}`);
    const file = ctx.sessionManager.getSessionFile();
    if (!file || !process.env.OMP_DELIVERY_ROOT || ctx.cwd !== process.env.OMP_DELIVERY_ROOT) {
      return denied("Use the delivery launcher with a persistent session at the repository root");
    }
    workflow ??= new Workflow(ctx.cwd);
    const wave = process.env.OMP_DELIVERY_WAVE;
    const batch = wave ? batchFor(workflow, wave, event.input) : undefined;
    admit(
      workflow,
      { id: ctx.sessionManager.getSessionId(), file, generation, wave },
      event.toolCallId,
      batch ?? event.input,
    );
    if (batch) return { input: batch };
  });
  pi.on("before_subagent_spawn", (event, ctx) => {
    if (
      !workflow ||
      event.invocationKind !== "task" ||
      !event.parentToolCallId ||
      event.itemIndex === undefined ||
      !event.spawnKey
    )
      return denied("No managed task claim");
    try {
      workflow.bind(
        ctx.sessionManager.getSessionId(),
        generation,
        event.parentToolCallId,
        event.itemIndex,
        event.spawnKey,
      );
    } catch (error) {
      // A thrown spawn handler does not stop OMP. Missing bindings also prevent promotion.
      return denied(String(error));
    }
  });
  pi.on("session_shutdown", () => {
    workflow?.db.close();
    workflow = undefined;
  });
}
