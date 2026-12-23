// Puts the macOS builds into the `latest.json` of a release, which is what the installed apps read.
//
// macOS is built apart (`release-macos.yml`) so that it never holds a version back, and it may
// finish before or after publishing. Two places call this, and between them it is never left out:
// `release.mjs` when publishing (before and after), and the `updater` job of `release-macos.yml`
// when it finishes, only if the version is already published. Whoever comes last finds the files.
//
//   node scripts/release-macos.mjs     # in GitHub Actions, or by hand after publishing by hand

import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { MAC_ARCHS, macPackage, withMac } from "./release-notes.mjs";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/**
 * Adds to `latest.json` the macOS builds the release already has. Returns their architectures
 * (empty: none yet), or null if it was only meant for a published release and it is a draft. `gh`
 * runs the command with its arguments and returns its output.
 */
export async function addMacBuilds({ gh, version, repo, onlyPublished = false, wait = 3000 }) {
	const tag = `v${version}`;
	let last;
	// It is read again after writing: the other caller may be writing at the same moment, and while
	// one replaces the file there is an instant without it.
	for (let i = 0; i < 6; i++) {
		if (i) await sleep(wait);
		try {
			const release = JSON.parse(gh("release", "view", tag, "--json", "isDraft,assets"));
			if (onlyPublished && release.isDraft) return null;
			const names = new Set(release.assets.map((a) => a.name));
			const archs = MAC_ARCHS.filter(
				(a) => names.has(macPackage(a)) && names.has(`${macPackage(a)}.sig`),
			);
			if (!archs.length) return [];

			const folder = mkdtempSync(join(tmpdir(), "tapete-latest-"));
			const patterns = ["latest.json", ...archs.map((a) => `${macPackage(a)}.sig`)];
			gh("release", "download", tag, ...patterns.flatMap((p) => ["--pattern", p]), "--dir", folder);
			const file = join(folder, "latest.json");
			const before = readFileSync(file, "utf8");
			const signatures = Object.fromEntries(
				archs.map((a) => [a, readFileSync(join(folder, `${macPackage(a)}.sig`), "utf8")]),
			);
			const after = withMac(before, version, repo, signatures);
			if (JSON.stringify(JSON.parse(before)) === JSON.stringify(JSON.parse(after))) return archs;
			writeFileSync(file, after);
			gh("release", "upload", tag, file, "--clobber");
			last = new Error(`latest.json of ${tag} does not keep the macOS builds.`);
		} catch (e) {
			last = e;
		}
	}
	throw last;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	const { version } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
	const repo =
		process.env.GITHUB_REPOSITORY ??
		execFileSync("gh", ["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"], {
			encoding: "utf8",
		}).trim();
	const gh = (...p) => execFileSync("gh", [...p, "--repo", repo], { encoding: "utf8" }).trim();
	const archs = await addMacBuilds({ gh, version, repo, onlyPublished: true });
	if (archs === null) console.log(`v${version} is still a draft: it is added on publishing.`);
	else console.log(`macOS in latest.json of v${version}: ${archs.join(", ") || "none yet"}.`);
}
