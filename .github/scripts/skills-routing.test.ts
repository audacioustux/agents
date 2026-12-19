import { afterEach, beforeEach, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

let root: string;
const cases = [
  ["p", "Pack a box", ["packing"]],
  ["n", "What time is it?", []],
  ["m", "Pack and ship my order", ["packing", "shipping"]],
];
const answers = [
  ["m", ["shipping", "packing"]],
  ["n", []],
  ["p", ["packing"]],
];
function put(path: string, value: unknown) {
  writeFileSync(join(root, path), JSON.stringify(value));
}
function run(...args: string[]) {
  const result = Bun.spawnSync([process.execPath, join(import.meta.dir, "skills-routing.ts"), ...args], {
    cwd: root,
  });
  return { code: result.exitCode, output: result.stdout.toString(), error: result.stderr.toString() };
}
function trial() {
  const { suite, catalog } = JSON.parse(run("prepare").output);
  return { suite, catalog, model: "example/model-1", settings: "low", answers };
}
const file = ".github/skill-routes/catalog.json";
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "routing-"));
  mkdirSync(join(root, ".github/skill-routes"), { recursive: true });
  for (const name of ["packing", "shipping"]) {
    const dir = join(root, ".agents/skills", name);
    mkdirSync(dir, { recursive: true });
    writeFileSync(
      join(dir, "SKILL.md"),
      `---\nname: ${name}\ndescription: Use when ${name}.\n---\nPrivate advice.`,
    );
  }
  put(file, cases);
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

test("a real prompt omits bodies and answer keys; exact sets survive reordering", () => {
  const { prompts } = JSON.parse(run("prepare").output);
  expect(prompts[0]).toContain("Pack a box");
  expect(prompts[0]).not.toContain("Private advice");
  expect(prompts[0]).not.toContain('["packing"]');
  put("run", trial());
  expect(run("score", "run").code).toBe(0);
  expect(JSON.parse(run("score", "run", "run").output).sameCatalog).toBe(true);
});
test("neighboring paraphrases are separated without dropping or repeating requests", () => {
  const panel = Array.from({ length: 21 }, (_, i) => [`id${i}`, `Pack crate ${i}`, ["packing"]] as const);
  put(file, panel);
  const { prompts } = JSON.parse(run("prepare").output) as { prompts: string[] };
  const batches = prompts.map(prompt => JSON.parse(prompt.split("\nRequests: ")[1]) as [string, string][]);
  const all = batches.flat().map(([id]) => id);
  expect(all.sort()).toEqual(panel.map(([id]) => id).sort());
  for (const batch of batches) {
    const ids = new Set(batch.map(([id]) => id));
    for (const id of ids) expect(ids.has(`id${Number(id.slice(2)) + 1}`)).toBe(false);
  }
});
test("one gain cannot hide one loss, a stolen negative or a missing second skill", () => {
  const sample = trial();
  put("prior", { ...sample, answers: [answers[0], answers[1], ["p", []]] });
  put("now", { ...sample, answers: [["m", ["packing"]], ["n", ["shipping"]], answers[2]] });
  const result = run("score", "now", "prior");
  expect(result.code).toBe(1);
  expect(JSON.parse(result.output)).toMatchObject({ passed: 1, gained: ["p"], lost: ["n", "m"] });
});
test("missing, repeated, extra and malformed observations are not completed trials", () => {
  const sample = trial();
  for (const [invalid, message] of [
    [answers.slice(1), "Missing answer"],
    [[answers[0], answers[0], answers[2]], "repeated answer ID"],
    [[...answers, ["extra", []]], "Unknown or repeated"],
    [[["m", ["shipping", "shipping"]], ...answers.slice(1)], "distinct skill names"],
    [[["m", "packing"], ...answers.slice(1)], "distinct skill names"],
  ] as const) {
    put("run", { ...sample, answers: invalid });
    const result = run("score", "run");
    expect(result.code).toBe(2);
    expect(result.error).toContain(message);
  }
});
test("changed cases, stale triggers and mismatched runs invalidate comparisons", () => {
  const sample = trial();
  put("run", sample);
  for (const override of [{ model: "other" }, { settings: "high" }, { suite: "0".repeat(64) }]) {
    put("old", { ...sample, ...override });
    expect(run("score", "run", "old").code).toBe(2);
  }
  put(file, [["p", "Pack a crate", ["packing"]], ...cases.slice(1)]);
  expect(run("score", "run").code).toBe(2);
  put(file, cases);
  writeFileSync(
    join(root, ".agents/skills/packing/SKILL.md"),
    "---\nname: packing\ndescription: Use when moving boxes.\n---\n",
  );
  expect(run("score", "run").code).toBe(2);
});
test("offline validation catches stale targets, missing solo coverage and duplicate prompts", () => {
  expect(run("check").code).toBe(2);
  put(".github/skill-routes/extra.json", [["s", "Send the package", ["shipping"]]]);
  expect(run("check").code).toBe(0);
  for (const extra of [
    ["x", "Handle returns", ["returns"]],
    ["s", "Other task", []],
    ["x", "Pack a box", []],
  ]) {
    put(file, [...cases, extra]);
    expect(run("check").code).toBe(2);
  }
});
