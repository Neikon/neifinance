// Release notes script test: build a throwaway git repo and check the
// changelog generated since the previous release tag (noise filtered out).
// Run on the host (git + bash already there): node --test tests/
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const repo = mkdtempSync(join(tmpdir(), "neifinance-release-notes-"));
const git = (args, env = {}) =>
  execFileSync("git", args, {
    cwd: repo,
    encoding: "utf8",
    env: { ...process.env, ...env },
  }).trim();

git(["init", "-q", "-b", "main"]);
git(["config", "user.email", "test@example.invalid"]);
git(["config", "user.name", "Test"]);

function commit(message) {
  execFileSync("git", ["commit", "-q", "--allow-empty", "-m", message], {
    cwd: repo,
    env: { ...process.env },
  });
}

const scriptPath = new URL("../scripts/release-notes.sh", import.meta.url).pathname;

function releaseNotes(currentTag) {
  return execFileSync("bash", [scriptPath], {
    cwd: repo,
    encoding: "utf8",
    env: {
      ...process.env,
      RELEASE_TAG: currentTag,
      REPOSITORY_SLUG: "Neikon/neifinance",
    },
  });
}

commit("Versión inicial");
git(["tag", "v26.12.10"]);

commit("Añade el detalle de movimientos");
commit("Reindexar el grafo de codebase-memory tras el commit");
commit("Release: no fallar al renombrar el instalador");

// A PR branch: its own commits are the changelog, not the merge subject.
git(["checkout", "-q", "-b", "feature/presupuesto"]);
commit("Objetivos de presupuesto editables");
git(["checkout", "-q", "main"]);
execFileSync("git", ["merge", "-q", "--no-ff", "feature/presupuesto",
  "-m", "Merge pull request #20 from Neikon/feature/presupuesto"], { cwd: repo });

test("release notes: changes since previous tag, noise and merges filtered", () => {
  const notes = releaseNotes("v26.12.10a");
  assert.match(notes, /^## Cambios desde v26\.12\.10$/m);
  assert.match(notes, /^- Añade el detalle de movimientos$/m);
  assert.match(notes, /^- Objetivos de presupuesto editables$/m);
  assert.doesNotMatch(notes, /Reindexar el grafo/);
  assert.doesNotMatch(notes, /Release: no fallar/);
  assert.doesNotMatch(notes, /Merge pull request/);
  assert.doesNotMatch(notes, /Versión inicial/);
  assert.match(notes,
    /\*\*Full Changelog\*\*: https:\/\/github\.com\/Neikon\/neifinance\/compare\/v26\.12\.10\.\.\.v26\.12\.10a/);
});

test("release notes: the previous tag moves forward once a release exists", () => {
  git(["tag", "v26.12.10a"]);
  commit("Corrige el tooltip del ratio");
  const notes = releaseNotes("v26.12.10b");
  assert.match(notes, /^## Cambios desde v26\.12\.10a$/m);
  assert.match(notes, /^- Corrige el tooltip del ratio$/m);
  assert.doesNotMatch(notes, /Añade el detalle de movimientos/);
});

test("release workflow publishes only the generated changelog as notes", () => {
  const yml = readFileSync(
    new URL("../.github/workflows/flatpak.yml", import.meta.url),
    "utf8",
  );
  const publish = yml.slice(yml.indexOf("publish-release:"));
  assert.match(publish, /scripts\/release-notes\.sh > release-notes\.md/);
  assert.match(publish, /gh release edit "\$\{RELEASE_TAG\}".*--notes-file release-notes\.md/s);
  assert.doesNotMatch(publish, /SmartScreen/);
});
