#!/usr/bin/env node
// Ships a new version end to end.
//
//   pnpm release patch               # 1.0.2 → 1.0.3
//   pnpm release minor               # 1.0.2 → 1.1.0
//   pnpm release major               # 1.0.2 → 2.0.0
//   pnpm release 1.4.0               # exact version
//   pnpm release patch --dry         # only checks and shows what it would do
//   pnpm release patch --publish    # publishes the draft without asking
//   pnpm release patch --notes "OCR fixes"           # release text
//   pnpm release patch --notes-file notes.md      # release text (Markdown)
//   pnpm release patch --no-notes   # only the usual fixed text
//
// Without any of the three notes options, it opens the editor ($VISUAL, $EDITOR,
// nano/vi or notepad) with a template in `tmp/` and the list of commits; empty
// stops before touching anything. The notes go into the draft before asking
// whether to publish it, with the workflow's fixed text below.
//
// Steps: checks that `main` is clean and up to date with origin → asks for the notes → bumps the
// version in the four places (package.json, tauri.conf.json, Cargo.toml, Cargo.lock)
// → «Version X» commit and push → waits for the CI of that commit → starts the
// `release` workflow (Linux and Windows installers and the Android APK in a
// draft) and, apart, `release-macos` → waits only for the first (a job GitHub had no machine for is started again
// by itself, see `rerunWithoutRunner`) → puts the notes into the draft and into its
// `latest.json` (what the app shows when announcing the new version) and adds
// the `android-aarch64` entry (URL of the APK and content of its `.sig`; the
// Android job does not touch `latest.json`: the desktop ones rewrite it in
// parallel) → asks whether to publish it. Publishing it creates
// the `vX` tag and, from that moment on, the installed apps see it.
// macOS never holds a version back: if it is ready it goes out with the rest; otherwise GitHub
// adds it to the published version when it finishes (`release-macos.mjs`), without this computer.
//
// Needs `git` and `gh` (logged in: `gh auth login`).

import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline/promises";
import { addMacBuilds } from "./release-macos.mjs";
import {
	apkName,
	cleanNotes,
	compose,
	failedJobs,
	hadNoRunner,
	MAC_ARCHS,
	readArgs,
	releaseFailures,
	template,
	USAGE,
	UsageError,
	updaterNotes,
	withAndroid,
} from "./release-notes.mjs";

const ROOT = new URL("..", import.meta.url).pathname;
const BRANCH = "main";
const PACKAGE_JSON = join(ROOT, "package.json");
const TAURI_CONF = join(ROOT, "src-tauri/tauri.conf.json");
const CARGO_TOML = join(ROOT, "src-tauri/Cargo.toml");
const CARGO_LOCK = join(ROOT, "src-tauri/Cargo.lock");
const SEMVER = /^\d+\.\d+\.\d+$/;

class Failure extends Error {}

let options;
try {
	options = readArgs(process.argv.slice(2));
} catch (e) {
	if (!(e instanceof UsageError)) throw e;
	console.error(`\n✖ ${e.message}\n${USAGE}`);
	process.exit(1);
}
const { bump, dry, publishNow } = options;

function run(cmd, params, { quiet = true } = {}) {
	try {
		return execFileSync(cmd, params, {
			cwd: ROOT,
			encoding: "utf8",
			stdio: ["ignore", "pipe", quiet ? "pipe" : "inherit"],
		}).trim();
	} catch (e) {
		const detail = `${e.stderr ?? ""}${e.stdout ?? ""}`.trim();
		throw new Failure(`"${cmd} ${params.join(" ")}" failed${detail ? `:\n${detail}` : "."}`);
	}
}
const git = (...p) => run("git", p);
const gh = (...p) => run("gh", p);

const step = (text) => console.log(`\n▸ ${text}`);

// With --dry a problem is reported and it goes on; otherwise it stops.
function problem(text) {
	if (!dry) throw new Failure(text);
	console.log(`  ⚠ ${text}`);
}

function versionIn(text, pattern, where) {
	const m = text.match(pattern);
	if (!m) throw new Failure(`Cannot find the version in ${where}.`);
	return m[1];
}

const read = (f) => readFileSync(f, "utf8");
const JSON_PATTERN = /"version":\s*"([^"]+)"/;
const CARGO_PATTERN = /^version = "([^"]+)"/m;
const LOCK_PATTERN = /(name = "tapete"\nversion = ")([^"]+)(")/;

function currentVersion() {
	const versions = {
		"package.json": versionIn(read(PACKAGE_JSON), JSON_PATTERN, "package.json"),
		"tauri.conf.json": versionIn(read(TAURI_CONF), JSON_PATTERN, "tauri.conf.json"),
		"Cargo.toml": versionIn(read(CARGO_TOML), CARGO_PATTERN, "Cargo.toml"),
		"Cargo.lock": versionIn(read(CARGO_LOCK), /name = "tapete"\nversion = "([^"]+)"/, "Cargo.lock"),
	};
	if (new Set(Object.values(versions)).size !== 1) {
		throw new Failure(
			`The versions do not match: ${Object.entries(versions)
				.map(([f, v]) => `${f} ${v}`)
				.join(", ")}. Fix it by hand before shipping a version.`,
		);
	}
	return versions["package.json"];
}

function nextVersion(current, bump) {
	if (SEMVER.test(bump)) return bump;
	const [ma, mi, pa] = current.split(".").map(Number);
	if (bump === "major") return `${ma + 1}.0.0`;
	if (bump === "minor") return `${ma}.${mi + 1}.0`;
	if (bump === "patch") return `${ma}.${mi}.${pa + 1}`;
	throw new Failure(USAGE);
}

function bumpVersion(next) {
	const replaceIn = (file, pattern, replacement) => {
		const before = read(file);
		const after = before.replace(pattern, replacement);
		if (before === after) throw new Failure(`Could not change the version in ${file}.`);
		writeFileSync(file, after);
	};
	replaceIn(PACKAGE_JSON, JSON_PATTERN, `"version": "${next}"`);
	replaceIn(TAURI_CONF, JSON_PATTERN, `"version": "${next}"`);
	replaceIn(CARGO_TOML, CARGO_PATTERN, `version = "${next}"`);
	replaceIn(CARGO_LOCK, LOCK_PATTERN, (_all, before, _old, after) => `${before}${next}${after}`);
}

async function ask(text) {
	const rl = createInterface({ input: process.stdin, output: process.stdout });
	try {
		return (await rl.question(text)).trim().toLowerCase();
	} finally {
		rl.close();
	}
}

// The commits since the last tag, for the notes template.
function commitsSinceLastTag() {
	let since = "";
	try {
		since = git("describe", "--tags", "--abbrev=0");
	} catch {
		// No tags: the latest commits.
	}
	const range = since ? [`${since}..HEAD`] : ["-20"];
	return git("log", "--oneline", "--no-decorate", ...range)
		.split("\n")
		.filter(Boolean);
}

function openEditor(file) {
	const editor =
		process.env.VISUAL ||
		process.env.EDITOR ||
		(process.platform === "win32"
			? "notepad"
			: spawnSync("which", ["nano"]).status === 0
				? "nano"
				: "vi");
	// The editor may carry arguments («code --wait»).
	const [cmd, ...params] = editor.split(" ").filter(Boolean);
	const r = spawnSync(cmd, [...params, file], {
		stdio: "inherit",
		shell: process.platform === "win32",
	});
	if (r.error || r.status !== 0) throw new Failure(`Could not open the editor "${editor}".`);
}

// The release notes (without the fixed text), or null with --no-notes.
function getNotes(version) {
	if (options.noNotes) return null;
	let text;
	if (options.notes !== undefined) {
		text = options.notes;
	} else if (options.notesFile !== undefined) {
		try {
			text = readFileSync(resolve(process.cwd(), options.notesFile), "utf8");
		} catch {
			throw new Failure(`Cannot read ${options.notesFile}.`);
		}
	} else {
		const folder = join(ROOT, "tmp");
		mkdirSync(folder, { recursive: true });
		const file = join(folder, `release-notes-v${version}.md`);
		writeFileSync(file, template(version, commitsSinceLastTag()));
		openEditor(file);
		text = readFileSync(file, "utf8");
	}
	const clean = cleanNotes(text);
	if (!clean) {
		throw new Failure("The notes are empty. Write them or use --no-notes for the fixed text.");
	}
	return clean;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// GitHub cancels a job after 15 minutes without a free machine. Nothing is lost by asking again: it
// does not keep a place in a queue. (The Macs, where it does happen, have `release-macos-retry.yml`.)
const MAX_RERUNS = 12;

// A `gh` that only reads, for the long waits: a network cut of a few minutes is not a failure.
async function ghRead(...p) {
	for (let i = 0; ; i++) {
		try {
			return gh(...p);
		} catch (e) {
			if (i === 20) throw e;
			await sleep(15_000);
		}
	}
}

// If what failed in a finished run is jobs GitHub had no machine for, starts them again and returns
// true. With a real desktop failure (or a job cancelled by hand) it touches nothing. The Android one
// does not count: it goes again with the others and, if it keeps failing, `waitForRun` decides.
async function rerunWithoutRunner(id) {
	const { jobs } = JSON.parse(await ghRead("run", "view", String(id), "--json", "jobs"));
	const waiting = [];
	for (const job of failedJobs(jobs)) {
		const notes = await ghRead("api", `repos/${repo()}/check-runs/${job.databaseId}/annotations`);
		if (hadNoRunner(JSON.parse(notes).map((a) => a.message))) waiting.push(job.name);
		else if (job.name !== "android") return false;
	}
	if (!waiting.length) return false;

	const attempt = async () =>
		Number(await ghRead("api", `repos/${repo()}/actions/runs/${id}`, "--jq", ".run_attempt"));
	const before = await attempt();
	console.log(`\n  ↻ GitHub had no machine for: ${waiting.join(", ")}. Again…`);
	gh("run", "rerun", String(id), "--failed");
	// Until the new attempt shows up, `gh run watch` would see the old one, already finished.
	for (let i = 0; i < 30; i++) {
		if ((await attempt()) > before) return true;
		await sleep(2000);
	}
	throw new Failure(`The run ${id} has not started again. Check the URL above.`);
}

// Follows a run to the end; true if it went well. `gh run watch` also ends with an error when the
// network drops, so it is the run that says whether it has finished.
async function watchRun(id) {
	for (;;) {
		try {
			// In plain sight: with the output captured the terminal stays silent for ~10 minutes
			// and looks hung (2026-10-13).
			execFileSync("gh", ["run", "watch", String(id), "--exit-status", "--interval", "10"], {
				cwd: ROOT,
				stdio: ["ignore", "inherit", "inherit"],
			});
			return true;
		} catch {
			const run = JSON.parse(
				await ghRead("run", "view", String(id), "--json", "status,conclusion"),
			);
			if (run.status === "completed") return run.conclusion === "success";
			await sleep(5000);
		}
	}
}

// Waits for a run to show up and follows it to the end. With `tolerateAndroid`,
// if only the `android` job fails (e.g. without the ANDROID_KEY_* secrets), it
// warns and returns `{ android: false }`: the desktop is published all the same,
// without the `android-aarch64` entry. If a desktop one fails, it stops as usual.
async function waitForRun(workflow, sha, since, extra = [], { tolerateAndroid = false } = {}) {
	let id;
	for (let i = 0; i < 30 && !id; i++) {
		const list = JSON.parse(
			gh(
				"run",
				"list",
				"--workflow",
				workflow,
				...extra,
				"--json",
				"databaseId,headSha,createdAt",
				"--limit",
				"10",
			),
		);
		id = list.find((r) => r.headSha === sha && new Date(r.createdAt) >= since)?.databaseId;
		if (!id) await sleep(4000);
	}
	if (!id) throw new Failure(`The run of "${workflow}" for ${sha.slice(0, 7)} does not show up.`);
	console.log(`  https://github.com/${repo()}/actions/runs/${id}`);
	let ok = await watchRun(id);
	for (let i = 0; !ok && i < MAX_RERUNS && (await rerunWithoutRunner(id)); i++) {
		ok = await watchRun(id);
	}
	if (!ok) {
		if (tolerateAndroid) {
			let failures = null;
			try {
				failures = releaseFailures(
					JSON.parse(gh("run", "view", String(id), "--json", "jobs")).jobs,
				);
			} catch {
				failures = null;
			}
			if (failures?.android && failures.desktop.length === 0) {
				console.warn(
					"\n  ⚠ Only the «android» job has failed (are the ANDROID_KEY_* secrets missing?)." +
						"\n  ⚠ Going on WITHOUT the APK: latest.json will not have «android-aarch64» and phones" +
						"\n  ⚠ will not see this version. If the draft has a stray .apk, delete it before publishing.\n",
				);
				return { android: false };
			}
			if (failures?.desktop.length) {
				throw new Failure(
					`"${workflow}" has failed in: ${failures.desktop.join(", ")}. Check the URL above.`,
				);
			}
		}
		throw new Failure(`"${workflow}" has failed. Check the URL above.`);
	}
	return { android: true };
}

let _repo;
function repo() {
	_repo ??= gh("repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner");
	return _repo;
}

async function main() {
	if (!bump) throw new Failure(USAGE);

	step("Checks");
	try {
		gh("auth", "status");
	} catch {
		throw new Failure("`gh` is not logged in: run `gh auth login`.");
	}
	const current = currentVersion();
	const next = nextVersion(current, bump);
	if (!SEMVER.test(next)) throw new Failure(`"${next}" is not an X.Y.Z version.`);
	if (next === current) throw new Failure(`You are already on ${current}.`);
	const tag = `v${next}`;
	console.log(`  ${current} → ${next}`);

	if (git("branch", "--show-current") !== BRANCH) problem(`You must be on "${BRANCH}".`);
	if (git("status", "--porcelain")) problem("There are uncommitted changes.");
	git("fetch", "origin", "--tags");
	if (git("rev-list", "--count", `HEAD..origin/${BRANCH}`) !== "0") {
		problem(`origin/${BRANCH} has commits you do not have: pull.`);
	}
	if (git("rev-list", "--count", `origin/${BRANCH}..HEAD`) !== "0") {
		problem(`You have unpushed commits: push them first (or they go inside ${next}).`);
	}
	if (git("tag", "--list", tag)) problem(`The tag ${tag} already exists.`);
	if (gh("release", "list", "--json", "tagName", "--jq", ".[].tagName").split("\n").includes(tag)) {
		problem(`There is already a ${tag} release on GitHub.`);
	}

	step("Release notes");
	const notes = getNotes(next);
	console.log(notes === null ? "  (only the fixed text)" : notes.replace(/^/gm, "  "));

	if (dry) {
		console.log(
			`\nDry run: it would bump the version to ${next}, commit, push, CI, release with these notes and publish.`,
		);
		return;
	}

	step(`Bumping the version to ${next}`);
	bumpVersion(next);
	git(
		"add",
		"package.json",
		"src-tauri/tauri.conf.json",
		"src-tauri/Cargo.toml",
		"src-tauri/Cargo.lock",
	);
	git("commit", "-m", `Version ${next}`);
	const sha = git("rev-parse", "HEAD");
	git("push", "origin", BRANCH);
	console.log(`  commit ${sha.slice(0, 7)} pushed`);

	step("Waiting for the CI");
	await waitForRun("ci.yml", sha, new Date(Date.now() - 60_000));

	step("Building the installers (about 12 minutes; macOS, apart)");
	const since = new Date(Date.now() - 5_000);
	gh("workflow", "run", "release.yml", "--ref", BRANCH);
	gh("workflow", "run", "release-macos.yml", "--ref", BRANCH);
	const { android } = await waitForRun(
		"release.yml",
		sha,
		since,
		["--event", "workflow_dispatch"],
		{ tolerateAndroid: true },
	);

	step("Draft ready");
	const draft = JSON.parse(
		gh("release", "view", tag, "--json", "isDraft,targetCommitish,assets,url"),
	);
	if (!draft.isDraft || draft.targetCommitish !== sha) {
		throw new Failure(`The ${tag} release is not the expected draft (${draft.url}).`);
	}
	console.log(`  ${draft.assets.length} files at ${draft.url}`);
	// The APK and its updater signature (`release.yml`, `android` job):
	// if the job went well, they have to be there.
	const apk = apkName(next);
	for (const name of android ? [apk, `${apk}.sig`] : []) {
		if (!draft.assets.some((a) => a.name === name)) {
			throw new Failure(
				`The draft does not have ${name} (${draft.url}). Are the ANDROID_KEY_* secrets there? Check the «android» job.`,
			);
		}
	}
	// Without it the installed apps do not hear about the new version.
	if (!draft.assets.some((a) => a.name === "latest.json")) {
		throw new Failure(
			`The draft does not have latest.json (${draft.url}). Are the TAURI_SIGNING_PRIVATE_KEY secrets there?`,
		);
	}
	if (notes !== null) {
		const file = join(ROOT, "tmp", `release-notes-v${next}-final.md`);
		mkdirSync(join(ROOT, "tmp"), { recursive: true });
		writeFileSync(file, compose(notes));
		gh("release", "edit", tag, "--notes-file", file);
		console.log("  notes put into the draft");
	}
	const jsonFolder = join(ROOT, "tmp", `latest-v${next}`);
	mkdirSync(jsonFolder, { recursive: true });
	const jsonFile = join(jsonFolder, "latest.json");
	gh(
		"release",
		"download",
		tag,
		"--pattern",
		"latest.json",
		...(android ? ["--pattern", `${apk}.sig`] : []),
		"--dir",
		jsonFolder,
		"--clobber",
	);
	try {
		const withNotes = updaterNotes(read(jsonFile), next, notes);
		if (android) {
			const apkSignature = read(join(jsonFolder, `${apk}.sig`));
			writeFileSync(jsonFile, withAndroid(withNotes, next, repo(), apkSignature));
		} else {
			writeFileSync(jsonFile, withNotes);
		}
	} catch (e) {
		throw new Failure(e.message);
	}
	gh("release", "upload", tag, jsonFile, "--clobber");
	console.log(
		android
			? "  notes and Android entry put into latest.json (what the app reads)"
			: "  notes put into latest.json (what the app reads); ⚠ without the Android entry",
	);

	const addMac = () => addMacBuilds({ gh, version: next, repo: repo() });
	await addMac();

	if (!android) {
		console.warn(
			"\n  ⚠ This version ships without an Android APK: fix the «android» job and upload it separately.",
		);
	}
	const publish =
		publishNow || ["s", "si", "sí", "y", "yes"].includes(await ask("\nPublish now? [y/N] "));
	if (!publish) {
		console.log(
			`\nIt stays as a draft. To publish it: gh release edit ${tag} --draft=false --latest && node scripts/release-macos.mjs`,
		);
		return;
	}
	gh("release", "edit", tag, "--draft=false", "--latest");
	console.log(`\n✔ Published: https://github.com/${repo()}/releases/tag/${tag}`);
	// Again: it may have finished between the first time and publishing.
	const mac = await addMac();
	console.log(
		mac.length === MAC_ARCHS.length
			? "  with macOS"
			: `  macOS is still building${mac.length ? ` (only ${mac.join(", ")} is ready)` : ""}: GitHub adds it to this version when it finishes; this computer can be turned off.\n` +
					`  https://github.com/${repo()}/actions/workflows/release-macos.yml`,
	);
}

main().catch((e) => {
	console.error(e instanceof Failure ? `\n✖ ${e.message}` : e);
	process.exit(1);
});
