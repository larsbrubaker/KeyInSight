// The license step against made-up checkouts laid out as every build lays them out.
import { afterEach, beforeEach, expect, test } from "bun:test";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { addLicenses, commitOf, TEXTS } from "./licenses.mjs";

let root;
const git = (dir, ...args) =>
  execFileSync("git", ["-C", dir, "-c", "user.name=t", "-c", "user.email=t@t", ...args], {
    encoding: "utf8",
  }).trim();

function checkout(dir) {
  mkdirSync(dir, { recursive: true });
  git(dir, "init", "-q");
  writeFileSync(join(dir, "file"), dir);
  git(dir, "add", "file");
  git(dir, "commit", "-q", "-m", "one");
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "keyinsight-licenses-"));
  const repo = join(root, "KeyInSight");
  for (const path of TEXTS) {
    mkdirSync(dirname(join(repo, path)), { recursive: true });
    writeFileSync(join(repo, path), `the text of ${path}`);
  }
  writeFileSync(join(repo, ".gitignore"), "verovio-rust\nlicenses\nkeyinsight-core\n.gitignore\n");
  for (const name of ["KeyInSight", "KeyInSight/verovio-rust", "agg-gui", "agg-rust", "tess2-rust"]) {
    checkout(join(root, name));
  }
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

test("the texts and every commit built go beside the page", () => {
  const out = join(root, "KeyInSight", "demo", "dist", "licenses");
  writeFileSync(join(root, "KeyInSight", ".git", "info", "exclude"), "demo\n");
  addLicenses(join(root, "KeyInSight"), out);
  expect(readdirSync(out).sort()).toEqual([...TEXTS.map((path) => basename(path)), "SOURCE.txt"].sort());
  for (const path of TEXTS) {
    expect(readFileSync(join(out, basename(path)), "utf8")).toBe(`the text of ${path}`);
  }
  const source = readFileSync(join(out, "SOURCE.txt"), "utf8");
  for (const [name, dir] of [
    ["KeyInSight", "KeyInSight"],
    ["verovio-rust", "KeyInSight/verovio-rust"],
    ["agg-gui", "agg-gui"],
    ["agg-rust", "agg-rust"],
    ["tess2-rust", "tess2-rust"],
  ]) {
    const commit = git(join(root, dir), "rev-parse", "HEAD");
    expect(source).toContain(`https://github.com/larsbrubaker/${name}.git ${commit}\n`);
  }
});

test("any missing text stops the build, by name", () => {
  for (const path of TEXTS) {
    const file = join(root, "KeyInSight", path);
    const text = readFileSync(file);
    rmSync(file);
    expect(() => addLicenses(join(root, "KeyInSight"), join(root, "out"))).toThrow(path);
    writeFileSync(file, text);
  }
});

test("the list names every text in licenses/ and every font's", () => {
  const repo = join(import.meta.dir, "..", "..");
  const listed = (dir, wanted) =>
    readdirSync(join(repo, dir)).filter(wanted).map((name) => `${dir}/${name}`);
  const fonts = listed("keyinsight-core/assets", (name) => /^(Inter|Cascadia|FontAwesome).*LICENSE/.test(name));
  expect([...TEXTS].sort()).toEqual([...listed("licenses", () => true), ...fonts].sort());
});

test("a missing sibling stops the build", () => {
  rmSync(join(root, "agg-rust"), { recursive: true });
  expect(() => addLicenses(join(root, "KeyInSight"), join(root, "out"))).toThrow("agg-rust");
});

test("a submodule that was never checked out is not given this repo's commit", () => {
  const verovio = join(root, "KeyInSight", "verovio-rust");
  rmSync(verovio, { recursive: true });
  mkdirSync(verovio);
  expect(() => commitOf(verovio)).toThrow("not a git checkout of its own");
});

test("a checkout with changes says so", () => {
  writeFileSync(join(root, "agg-gui", "file"), "changed");
  expect(commitOf(join(root, "agg-gui"))).toMatch(/^[0-9a-f]{40} \(with local changes\)$/);
});
