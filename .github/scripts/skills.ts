import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { mkdirSync, readFileSync, readdirSync, writeFileSync, chmodSync, lstatSync } from "node:fs";
import { dirname, join, posix } from "node:path";

const owner = "audacioustux/agents";
const prefix = ".agents/skills/";
const revision = /^[0-9a-f]{40}$/;
const usage = `From the repository root, run bun .github/scripts/skills.ts COMMAND:
  check                      verify the working catalog offline
  watch                      compare reviewed GitHub revisions (requires gh auth)
  compare SHA PROFILE        report differences from SHA under PROFILE/skills
  stage SHA NEW_PROFILE      write a new, inactive profile; never overwrite
Example: bun .github/scripts/skills.ts stage "$approved_commit" ./release
SHA must be a full local commit ID. compare exits 1 on drift; errors exit 2.`;

type File = { bytes: Buffer; executable: boolean };
type Files = Map<string, File>;
type Source = { repo?: string; sha?: string; url?: string };
type RecordEntry = {
  owned: boolean;
  presentInTree?: boolean;
  files: Record<
    string,
    { sha256: string; executable?: boolean; upstream?: { status: string; sha256?: string } }
  >;
  upstream?: Source[];
  references?: Source[];
};
type Review = { sha: string; license: string; scope: string; note: string; disposition: string };
type Catalog = {
  skills: Record<string, RecordEntry>;
  upstreams: Record<string, Source>;
  reviews: Record<string, Review>;
};
function requireThat(ok: unknown, message: string): asserts ok {
  if (!ok) throw Error(message);
}
function disk(root: string, sub = "", files: Files = new Map()): Files {
  const folder = join(root, sub);
  requireThat(lstatSync(folder).isDirectory(), `Expected directory: ${folder}`);
  for (const item of readdirSync(folder, { withFileTypes: true })) {
    const key = posix.join(sub, item.name);
    if (item.isDirectory()) disk(root, key, files);
    else {
      requireThat(item.isFile(), `Not a regular file: ${key}`);
      const path = join(root, key);
      files.set(key, { bytes: readFileSync(path), executable: !!(lstatSync(path).mode & 0o111) });
    }
  }
  return files;
}
function validate(catalog: Catalog, files: Files) {
  const { reviews, skills, upstreams } = catalog;
  const owned = Object.keys(skills).filter((name) => skills[name].owned);
  requireThat(owned.length, "Empty catalog");
  for (const [repo, review] of Object.entries(reviews)) {
    requireThat(
      /^[\w.-]+\/[\w.-]+$/.test(repo) &&
        revision.test(review.sha) &&
        review.scope?.trim() &&
        review.license?.trim() &&
        review.note?.trim() &&
        [
          "unchanged",
          "irrelevant",
          "covered",
          "superseded",
          "rejected",
          "adapted",
          "candidate",
          "unresolved",
        ].includes(review.disposition),
      `Invalid source review: ${repo}`,
    );
  }
  function checkSource(repo: string, sha?: string) {
    requireThat(repo === owner || Object.hasOwn(reviews, repo), `Unreviewed source: ${repo}`);
    if (sha !== undefined) requireThat(revision.test(sha), `Invalid derivation pin: ${repo}`);
  }
  for (const [repo, source] of Object.entries(upstreams)) checkSource(repo, source.sha);
  const expected = new Set<string>();
  for (const [name, item] of Object.entries(skills)) {
    requireThat(
      typeof item.owned === "boolean" && (item.presentInTree ?? item.owned) === item.owned,
      `Ownership mismatch: ${name}`,
    );
    for (const ref of [...(item.upstream ?? []), ...(item.references ?? [])]) {
      if (ref.repo) {
        checkSource(ref.repo, ref.sha);
        if (item.owned) requireThat(ref.sha, `Missing source pin: ${name} ${ref.repo}`);
      } else requireThat(ref.url?.startsWith("https://"), `Invalid reference: ${name}`);
    }
    if (!item.owned) {
      requireThat(!Object.keys(item.files).length, `Unowned files: ${name}`);
      continue;
    }
    requireThat(
      /^[a-z0-9]+(-[a-z0-9]+)*$/.test(name) && name.length <= 64 && item.files["SKILL.md"],
      `Invalid skill: ${name}`,
    );
    for (const [rel, record] of Object.entries(item.files)) {
      const key = `${name}/${rel}`;
      expected.add(key);
      const file = files.get(key);
      requireThat(file, `Missing: ${key}`);
      requireThat(
        createHash("sha256").update(file.bytes).digest("hex") === record.sha256,
        `Digest mismatch: ${key}`,
      );
      requireThat(file.executable === (record.executable ?? false), `Executable bit mismatch: ${key}`);
      const origin = record.upstream;
      if (origin?.sha256)
        requireThat(
          (origin.status === "identical") === (origin.sha256 === record.sha256),
          `Upstream status mismatch: ${key}`,
        );
    }
    const text = files.get(`${name}/SKILL.md`)!.bytes.toString();
    const header = /^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)/.exec(text);
    requireThat(header, `Missing frontmatter: ${name}`);
    const meta = Bun.YAML.parse(header[1]) as {
      name: string;
      description: string;
      uses?: { name: string; source: string }[];
    };
    requireThat(
      meta?.name === name &&
        typeof meta.description === "string" &&
        /^Use (when|before) \S/.test(meta.description) &&
        meta.description.length <= 1024 &&
        (meta.uses === undefined || Array.isArray(meta.uses)),
      `Invalid frontmatter: ${name}`,
    );
    for (const use of meta.uses ?? [])
      requireThat(
        use.source === owner && owned.includes(use.name),
        `Unknown handoff: ${name} → ${use.name}`,
      );
  }
  for (const [key, file] of files) {
    requireThat(/^[\w./-]+$/.test(key), `Unsupported path: ${key}`);
    requireThat(expected.has(key), `Unrecorded: ${key}`);
    if (!key.endsWith(".md")) continue;
    const prose = file.bytes.toString().replace(/```[\s\S]*?```/g, "");
    for (const [, link] of prose.matchAll(/\]\(<?([^#:)\s>]+)(?:#[^)>]*)?>?(?:\s+"[^"]*")?\)/g)) {
      const target = posix.join(posix.dirname(key), link);
      requireThat(
        files.has(target) ||
          (target.endsWith("/") && [...files.keys()].some((path) => path.startsWith(target))),
        `Broken link: ${key} → ${link}`,
      );
    }
  }
  return owned;
}

// Read Git objects directly. No checkout, filters, archive substitutions or working-tree overlay.
function snapshot(sha: string) {
  requireThat(revision.test(sha), "Supply the full approved commit SHA");
  function git(args: string[], stdin?: string) {
    const p = Bun.spawnSync(["git", "--no-replace-objects", ...args], {
      stdin: stdin === undefined ? "ignore" : Buffer.from(stdin),
    });
    requireThat(p.exitCode === 0, p.stderr.toString());
    return p.stdout;
  }
  requireThat(git(["cat-file", "-t", sha]).toString().trim() === "commit", "Not a commit");
  const trees = new Map<string, string>();
  const blobs = [];
  for (const row of git(["ls-tree", "-rtz", sha, "--", "provenance.json", prefix]).toString().split("\0")) {
    if (!row) continue;
    const [info, path] = row.split("\t");
    const [mode, kind, id] = info.split(" ");
    requireThat(
      /^[\w./-]+$/.test(path) &&
        !path.split("/").includes("..") &&
        !row.includes("\t", row.indexOf("\t") + 1),
      `Unsupported path: ${row}`,
    );
    if (kind === "tree") {
      trees.set(path, id);
      continue;
    }
    requireThat(mode === "100644" || mode === "100755", `Unsupported Git entry: ${path}`);
    if (path === prefix + "README.md") continue;
    blobs.push({ id, path, executable: mode === "100755" });
  }
  const output = git(["cat-file", "--batch"], blobs.map((b) => b.id + "\n").join(""));
  let offset = 0;
  const files: Files = new Map();
  let catalog: Catalog | undefined;
  for (const { id, path, executable } of blobs) {
    const end = output.indexOf(10, offset);
    const [oid, type, size] = output.toString("ascii", offset, end).split(" ");
    requireThat(
      oid === id && type === "blob" && output[end + 1 + Number(size)] === 10,
      `Incomplete object: ${path}`,
    );
    const bytes = output.subarray(end + 1, end + 1 + Number(size));
    offset = end + 2 + Number(size);
    if (path === "provenance.json") catalog = JSON.parse(bytes.toString());
    else files.set(path.slice(prefix.length), { bytes, executable });
  }
  requireThat(catalog, "Missing provenance.json");
  const names = validate(catalog, files);
  const now = new Date().toISOString();
  const skills = Object.fromEntries(
    names.map((name) => [
      name,
      {
        source: owner,
        sourceType: "github",
        sourceUrl: `https://github.com/${owner}.git`,
        ref: sha,
        commit: sha,
        skillPath: `${prefix}${name}/SKILL.md`,
        skillFolderHash: trees.get(prefix + name),
        installMode: "copy",
        installedAt: now,
        updatedAt: now,
      },
    ]),
  );
  return { files, skills };
}

function release(action: string, sha: string, profile: string) {
  const { files, skills } = snapshot(sha);
  const folder = join(profile, "skills");
  const lock = join(profile, ".skill-lock.json");
  if (action === "stage") {
    mkdirSync(profile, { mode: 0o700 }); // Exclusive reservation; even an empty existing directory belongs to someone else.
    for (const [name, file] of files) {
      const dest = join(folder, name);
      mkdirSync(dirname(dest), { recursive: true });
      writeFileSync(dest, file.bytes, { flag: "wx" });
      chmodSync(dest, file.executable ? 0o755 : 0o644);
    }
    writeFileSync(lock, JSON.stringify({ version: 3, skills }, null, 2) + "\n", { flag: "wx" });
  }
  const actual = disk(folder);
  const differences = [];
  for (const name of new Set([...files.keys(), ...actual.keys()])) {
    const a = actual.get(name),
      b = files.get(name);
    if (!a || !b || a.executable !== b.executable || !a.bytes.equals(b.bytes)) differences.push(name);
  }
  const installed = JSON.parse(readFileSync(lock, "utf8"));
  if (
    installed.version !== 3 ||
    Object.keys(installed).some(
      (k) => !["version", "skills", "dismissed", "lastSelectedAgents"].includes(k),
    )
  )
    differences.push(".skill-lock.json: schema");
  for (const name of new Set([...Object.keys(skills), ...Object.keys(installed.skills)])) {
    const a = installed.skills[name],
      b = skills[name];
    if (!a || !b || !isDeepStrictEqual({ ...a, installedAt: b.installedAt, updatedAt: b.updatedAt }, b))
      differences.push(`.skill-lock.json: ${name}`);
  }
  console.log(JSON.stringify({ action, sha, profile, differences }));
  return differences.length ? 1 : 0;
}

function watch(reviews: Catalog["reviews"]) {
  const repos = Object.keys(reviews);
  if (!repos.length) {
    console.log(JSON.stringify({ repositories: 0, changed: 0, missing: 0 }));
    return 0;
  }
  const query =
    "{" +
    repos
      .map((repo, i) => {
        const [org, name] = repo.split("/");
        return `r${i}:repository(owner:"${org}",name:"${name}"){defaultBranchRef{target{oid}}}`;
      })
      .join(" ") +
    "}";
  const p = Bun.spawnSync(["gh", "api", "graphql", "-f", `query=${query}`]);
  if (!p.stdout.length) throw Error(p.stderr.toString() || "GitHub unavailable");
  const { data, errors } = JSON.parse(p.stdout.toString());
  let missing = 0,
    changed = 0;
  for (const [i, repo] of repos.entries()) {
    const sha = data?.["r" + i]?.defaultBranchRef?.target?.oid;
    const review = reviews[repo];
    if (!revision.test(sha)) {
      console.log(`${repo}: unavailable`);
      missing++;
    } else if (sha !== review.sha) {
      console.log(`${repo}: inspect https://github.com/${repo}/compare/${review.sha}...${sha}`);
      changed++;
    }
  }
  console.log(JSON.stringify({ repositories: repos.length, changed, missing }));
  return missing || p.exitCode || errors?.length ? 2 : 0;
}

async function main([command, ...args]: string[]) {
  if (command === "--help") {
    console.log(usage);
    return 0;
  }
  if ((command === "stage" || command === "compare") && args.length === 2)
    return release(command, args[0], args[1]);
  if (args.length || !["check", "watch"].includes(command)) throw Error(usage);
  const catalog: Catalog = JSON.parse(readFileSync("provenance.json", "utf8"));
  const files = disk(prefix);
  files.delete("README.md");
  const names = validate(catalog, files);
  if (command === "watch") return watch(catalog.reviews);
  console.log(
    JSON.stringify({
      owned: names.length,
      files: files.size,
      sources: Object.keys(catalog.reviews).length,
    }),
  );
  return 0;
}
try {
  process.exitCode = await main(Bun.argv.slice(2));
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 2;
}
