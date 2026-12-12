// Release version script test: build a throwaway git repo and check the
// YY.MM.DD version plus tag suffix (first merge of the day has no letter).
// Run on the host (git + bash already there): node --test tests/
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const repo = mkdtempSync(join(tmpdir(), "neifinance-release-version-"));
const git = (args, env = {}) =>
  execFileSync("git", args, {
    cwd: repo,
    encoding: "utf8",
    env: { ...process.env, ...env },
  }).trim();

git(["init", "-q"]);
git(["config", "user.email", "test@example.invalid"]);
git(["config", "user.name", "Test"]);

function commit(message, date) {
  execFileSync("git", ["commit", "-q", "--allow-empty", "-m", message], {
    cwd: repo,
    env: {
      ...process.env,
      GIT_AUTHOR_DATE: date,
      GIT_COMMITTER_DATE: date,
    },
  });
}

const scriptPath = new URL("../scripts/release-version.sh", import.meta.url).pathname;

function releaseVersion() {
  const out = execFileSync("bash", [scriptPath], {
    cwd: repo,
    encoding: "utf8",
    env: { ...process.env, TZ: "Europe/Madrid" },
  });
  return Object.fromEntries(
    out
      .trim()
      .split("\n")
      .map((line) => line.split(/=(.*)/s).slice(0, 2)),
  );
}

test("release version: Madrid date, first tag bare, second gets suffix a", () => {
  // 23:30 UTC on Dec 9 is already Dec 10 in Europe/Madrid.
  commit("first", "2026-12-09T23:30:00+00:00");
  assert.deepEqual(releaseVersion(), {
    version: "26.12.10",
    tag: "v26.12.10",
  });

  commit("second", "2026-12-10T10:00:00+01:00");
  assert.deepEqual(releaseVersion(), {
    version: "26.12.10",
    tag: "v26.12.10a",
  });
});

test("release workflow stamps the app version into both binary builds", () => {
  // The version job computes YY.MM.DD once; Linux (build-binaries) and
  // Windows (build-windows) must both stamp it into tauri.conf.json before
  // compiling, or the About version (getVersion) drifts from the release.
  const yml = readFileSync(
    new URL("../.github/workflows/flatpak.yml", import.meta.url),
    "utf8",
  );
  const linuxJob = yml.slice(yml.indexOf("build-binaries:"), yml.indexOf("build-flatpak:"));
  assert.match(linuxJob, /needs: version/);
  const stampAt = linuxJob.indexOf("Stamp app version");
  const buildAt = linuxJob.indexOf("Build release binaries");
  assert.ok(stampAt > -1, "build-binaries has no Stamp app version step");
  assert.ok(stampAt < buildAt, "stamp must run before compiling the binaries");
  assert.equal(yml.split("Stamp app version").length - 1, 2);
});

test("flatpak job makes image installs updatable before assembling (EXDEV workaround)", () => {
  // flatpak/flatpak-github-actions#267: on some runner hosts overlayfs
  // cannot rename image-layer directories, so updating the baked-in SDK
  // fails with "Invalid cross-device link". The copy-up step must run
  // before the builder action.
  const yml = readFileSync(
    new URL("../.github/workflows/flatpak.yml", import.meta.url),
    "utf8",
  );
  const job = yml.slice(yml.indexOf("build-flatpak:"), yml.indexOf("build-windows:"));
  const copyAt = job.indexOf("Copy Flatpak installations into writable layer if needed");
  const assembleAt = job.indexOf("Assemble Flatpak repo (flatpak-builder)");
  assert.ok(copyAt > -1, "build-flatpak has no copy-up step");
  assert.ok(copyAt < assembleAt, "copy-up step must run before assembling");
  assert.match(job, /\.copy-up/);
});
