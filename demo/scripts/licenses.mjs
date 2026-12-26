// Puts the license texts and the commits built into the web bundle: dist/licenses/.
//
// verovio-rust (LGPL-3.0) is linked into the wasm, so whoever is served the web version must be
// served its license texts, the notice, and where the exact source is. `bun run build` runs this
// after vite, so every host that serves dist/ serves them, whoever built it. The fonts' licenses
// (SIL OFL 1.1) go with them. SOURCE.txt names the
// commit of this repo, of verovio-rust (its submodule) and of the siblings it builds against, as
// the release source archive's SIBLINGS.txt does.
//
// It expects the layout every build uses (docs/architecture.md): agg-gui, agg-rust and tess2-rust
// beside this repo. A commit it can't read stops the build: a bundle that can't say what it was
// built from must not ship. Nor must one without its licenses: a missing text stops it too.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

// Every text the bundle must carry, from this repo's root: verovio-rust's (and its Leipzig font's)
// and those of the fonts compiled into the wasm. The releases ship the same ones
// (.github/workflows/release.yml, `files`).
export const TEXTS = [
  "licenses/Leipzig-LICENSE-OFL.txt",
  "licenses/verovio-COPYING.LESSER.txt",
  "licenses/verovio-COPYING.txt",
  "licenses/verovio-NOTICE.txt",
  "keyinsight-core/assets/Inter-LICENSE.txt",
  "keyinsight-core/assets/CascadiaCode-LICENSE-OFL.txt",
  "keyinsight-core/assets/FontAwesome-LICENSE-OFL.txt",
];

const SIBLINGS = ["agg-gui", "agg-rust", "tess2-rust"];

function git(dir, ...args) {
  try {
    return execFileSync("git", ["-C", dir, ...args], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    }).trim();
  } catch (error) {
    const reason = String(error.stderr || error.message).trim();
    throw new Error(`licenses: cannot read the commit of ${dir}: ${reason}`);
  }
}

/** The commit `dir` is checked out at, saying so when it holds changes that commit doesn't. */
export function commitOf(dir) {
  // git answers for the repo *around* a plain folder, so a submodule that was never checked out
  // would report this repo's commit as its own.
  if (git(dir, "rev-parse", "--show-prefix") !== "") {
    throw new Error(`licenses: ${dir} is not a git checkout of its own (git submodule update --init?)`);
  }
  const commit = git(dir, "rev-parse", "HEAD");
  return git(dir, "status", "--porcelain") === "" ? commit : `${commit} (with local changes)`;
}

/** SOURCE.txt for the checkout at `repo`. */
export function sourceText(repo) {
  const line = (name, dir) => `https://github.com/larsbrubaker/${name}.git ${commitOf(dir)}`;
  return [
    "The commits this web version was built from. Clone KeyInSight, agg-gui, agg-rust and",
    "tess2-rust beside each other and check out each one's commit. KeyInSight pins verovio-rust",
    "as a git submodule (git submodule update --init verovio-rust). See verovio-NOTICE.txt.",
    "",
    line("KeyInSight", repo),
    line("verovio-rust", join(repo, "verovio-rust")),
    ...SIBLINGS.map((name) => line(name, resolve(repo, "..", name))),
    "",
  ].join("\n");
}

/** Copies every one of TEXTS from `repo` into `out` and writes SOURCE.txt beside them. */
export function addLicenses(repo, out) {
  const missing = TEXTS.filter((path) => !existsSync(join(repo, path)));
  if (missing.length > 0) {
    throw new Error(`licenses: missing from ${repo}: ${missing.join(", ")}`);
  }
  const source = sourceText(repo);
  mkdirSync(out, { recursive: true });
  for (const path of TEXTS) {
    copyFileSync(join(repo, path), join(out, basename(path)));
  }
  writeFileSync(join(out, "SOURCE.txt"), source);
  return source;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const demo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
  try {
    console.log(addLicenses(resolve(demo, ".."), join(demo, "dist", "licenses")));
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
