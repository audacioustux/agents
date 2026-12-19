import { afterEach, beforeEach, expect, test } from "bun:test";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

const entry = "---\nname: sample\ndescription: Use when comparing samples.\n---\n[details](notes.md)\n";
const digest = (text: string) => new Bun.CryptoHasher("sha256").update(text).digest("hex");
let root: string, dir: string, profile: string;
function manifest(body = entry) {
  writeFileSync(
    join(root, "provenance.json"),
    JSON.stringify({
      upstreams: {},
      reviews: {
        "example/project": {
          sha: "a".repeat(40),
          license: "MIT",
          scope: "README",
          disposition: "covered",
          note: "Already local.",
        },
      },
      skills: {
        sample: {
          owned: true,
          origin: "native",
          files: { "SKILL.md": { sha256: digest(body) }, "notes.md": { sha256: digest("original") } },
        },
        old: { owned: false, files: {} },
      },
    }),
  );
}
function run(...args: string[]) {
  const p = Bun.spawnSync([process.execPath, join(import.meta.dir, "skills.ts"), ...args], { cwd: root });
  return [p.exitCode, p.stdout.toString() + p.stderr.toString()] as const;
}
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "skill-gate-"));
  dir = join(root, ".agents/skills/sample");
  profile = join(root, "release");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "SKILL.md"), entry);
  writeFileSync(join(dir, "notes.md"), "original");
  writeFileSync(join(dir, "../README.md"), "catalog only");
  manifest();
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

test("drift and undeclared companions cannot hide behind a matching entry point", () => {
  expect(run("check")[0]).toBe(0);
  writeFileSync(join(dir, "notes.md"), "edited");
  expect(run("check")[1]).toContain("notes.md");
  writeFileSync(join(dir, "notes.md"), "original");
  writeFileSync(join(dir, "unexpected.sh"), "");
  expect(run("check")[1]).toContain("unexpected.sh");
});
test("mode changes require a recorded decision", () => {
  chmodSync(join(dir, "notes.md"), 0o755);
  expect(run("check")[1]).toContain("notes.md");
});
test("unregistered sources and non-commit pins are rejected", () => {
  const path = join(root, "provenance.json");
  const p = JSON.parse(readFileSync(path, "utf8"));
  p.upstreams["example/unreviewed"] = {};
  writeFileSync(path, JSON.stringify(p));
  expect(run("check")[1]).toContain("example/unreviewed");
  p.upstreams = {};
  p.reviews["example/project"].sha = "HEAD";
  writeFileSync(path, JSON.stringify(p));
  expect(run("check")[1]).toContain("example/project");
});
test("an empty watch has no remote dependency", () => {
  const path = join(root, "provenance.json");
  const p = JSON.parse(readFileSync(path, "utf8"));
  p.reviews = {};
  writeFileSync(path, JSON.stringify(p));
  const [status, out] = run("watch");
  expect(status).toBe(0);
  expect(JSON.parse(out)).toEqual({ repositories: 0, changed: 0, missing: 0 });
});
test("retired skills and symlinks are not installable", () => {
  mkdirSync(join(dir, "../old"));
  writeFileSync(join(dir, "../old/SKILL.md"), entry);
  expect(run("check")[1]).toContain("old");
  rmSync(join(dir, "../old"), { recursive: true });
  symlinkSync("notes.md", join(dir, "alias"));
  expect(run("check")[1]).toContain("alias");
});
test("even correctly hashed files need resolvable handoffs and links", () => {
  for (const [body, missing] of [
    [entry.replace("notes.md", "lost.md"), "lost.md"],
    [
      entry.replace(
        "---\n[details]",
        "uses:\n  - name: gone\n    source: audacioustux/agents\n---\n[details]",
      ),
      "gone",
    ],
  ]) {
    writeFileSync(join(dir, "SKILL.md"), body);
    manifest(body);
    expect(run("check")[1]).toContain(missing);
  }
});
test("release uses only the requested commit, pins its folder trees and refuses overwrite", () => {
  function git(...args: string[]) {
    const p = Bun.spawnSync(["git", ...args], {
      cwd: root,
      env: { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" },
    });
    if (p.exitCode) throw Error(p.stderr.toString());
    return p.stdout.toString().trim();
  }
  git("init", "-q");
  git("add", ".");
  const sha = git(
    "-c",
    "user.name=Fixture",
    "-c",
    "user.email=fixture@example.invalid",
    "commit-tree",
    git("write-tree"),
    "-m",
    "snapshot",
  );
  writeFileSync(join(dir, "notes.md"), "dirty");
  expect(run("stage", "HEAD", profile)[0]).not.toBe(0);
  expect(existsSync(profile)).toBe(false);
  expect(run("stage", sha, profile)[0]).toBe(0);
  expect(JSON.parse(readFileSync(join(profile, ".skill-lock.json"), "utf8")).skills.sample).toMatchObject({
    commit: sha,
    skillFolderHash: git("rev-parse", sha + ":.agents/skills/sample"),
  });
  expect(run("compare", sha, profile)[0]).toBe(0);
  expect(existsSync(join(profile, "skills/README.md"))).toBe(false);
  expect(readFileSync(join(profile, "skills/sample/notes.md"), "utf8")).toBe("original");
  const lock = join(profile, ".skill-lock.json");
  const original = readFileSync(lock, "utf8");
  const edited = JSON.parse(original);
  edited.skills.sample.sourceUrl = "https://example.org/other.git";
  writeFileSync(lock, JSON.stringify(edited));
  expect(run("compare", sha, profile)[0]).toBe(1);
  writeFileSync(lock, original);
  const local = join(profile, "skills/sample/notes.md");
  writeFileSync(local, "user change");
  expect(run("compare", sha, profile)[1]).toContain("notes.md");
  expect(run("stage", sha, profile)[0]).not.toBe(0);
  expect(readFileSync(local, "utf8")).toBe("user change");
});
