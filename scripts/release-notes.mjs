// What `release.mjs` does without git or gh: reading the options and preparing the release text.
// Kept apart so that it can be tested (vitest).

/** The text the `release.yml` workflow always puts; it goes at the end of the notes. */
export const FIXED_TEXT =
	"Tapete installers (https://tapete.zodhub.app). No code signing: see the README.";

export const USAGE =
	"Usage: pnpm release <patch|minor|major|X.Y.Z> [--dry] [--publish]\n" +
	'                    [--notes "text" | --notes-file PATH | --no-notes]';

export class UsageError extends Error {}

/** The command line options. Those that carry a value take it from the next argument. */
export function readArgs(argv) {
	const r = {
		bump: undefined,
		dry: false,
		publishNow: false,
		notes: undefined,
		notesFile: undefined,
		noNotes: false,
	};
	for (let i = 0; i < argv.length; i++) {
		const arg = argv[i];
		const value = () => {
			const v = argv[++i];
			if (v === undefined || v.startsWith("--")) throw new UsageError(`Missing value for ${arg}.`);
			return v;
		};
		if (arg === "--dry") r.dry = true;
		else if (arg === "--publish") r.publishNow = true;
		else if (arg === "--no-notes") r.noNotes = true;
		else if (arg === "--notes") r.notes = value();
		else if (arg === "--notes-file") r.notesFile = value();
		else if (arg.startsWith("--")) throw new UsageError(`Unknown option ${arg}.`);
		else if (r.bump === undefined) r.bump = arg;
		else throw new UsageError(`Unexpected "${arg}".`);
	}
	const sources = [r.notes !== undefined, r.notesFile !== undefined, r.noNotes];
	if (sources.filter(Boolean).length > 1) {
		throw new UsageError("Choose only one: --notes, --notes-file or --no-notes.");
	}
	return r;
}

/** Removes the `<!-- … -->` comments (the template ones) and the surrounding whitespace. */
export function cleanNotes(text) {
	return text
		.replace(/<!--[\s\S]*?-->/g, "")
		.replace(/\n{3,}/g, "\n\n")
		.trim();
}

/** What is opened in the editor when the notes are not passed. */
export function template(version, commits) {
	const list = commits.length
		? commits.map((c) => `  ${c}`).join("\n")
		: "  (none since the last tag)";
	return [
		`<!-- Release notes for v${version}. Write below, in Markdown.`,
		"     The lines between these comments are left out. Save and close to continue;",
		"     if you leave it empty, it stops without touching anything.",
		"",
		"     Commits since the last version:",
		list,
		"-->",
		"",
		"",
	].join("\n");
}

/** The notes that go in the release: the written ones and, below, the fixed text. */
export function compose(notes) {
	const clean = cleanNotes(notes);
	return clean ? `${clean}\n\n${FIXED_TEXT}\n` : `${FIXED_TEXT}\n`;
}

/**
 * The updater's `latest.json` with the real notes: the workflow puts the fixed text in it, which
 * says nothing inside the app. Without notes, empty. Fails if it is not the `latest.json` of the
 * expected version.
 */
export function updaterNotes(json, version, notes) {
	const data = JSON.parse(json);
	if (data.version !== version || typeof data.platforms !== "object" || !data.platforms) {
		throw new Error(`latest.json is not the one for ${version}.`);
	}
	data.notes = notes === null ? "" : cleanNotes(notes);
	return `${JSON.stringify(data, null, 2)}\n`;
}

/** The Android APK that the `android` job of `release.yml` uploads (arm64 only). */
export function apkName(version) {
	return `Tapete_${version}_android-arm64.apk`;
}

/** The `latest.json` key for the APK: `android-<architecture>` (`.target(…)` in `updater.rs`). */
export const ANDROID_TARGET = "android-aarch64";

/**
 * Adds the Android APK entry (`android-aarch64`) to the updater's `latest.json`, with its URL and
 * the updater signature (the content of its `.sig`). The workflow's `android` job does not touch
 * `latest.json` (the desktop ones rewrite it in parallel): this script does it at the end. What is
 * already there (desktop, notes, date) is left alone. Fails if it is not the `latest.json` of the
 * expected version or if the signature is empty.
 */
export function withAndroid(json, version, repo, signatureText) {
	return withPackages(json, version, repo, [
		{ targets: [ANDROID_TARGET], file: apkName(version), signatureText },
	]);
}

/** The Mac architectures, as Tauri names them in the `latest.json` keys. */
export const MAC_ARCHS = ["aarch64", "x86_64"];

/** The macOS package the updater downloads, with the name `tauri-action` gives it. */
export function macPackage(arch) {
	return `Tapete_${arch === "x86_64" ? "x64" : arch}.app.tar.gz`;
}

/**
 * Adds the macOS builds to the updater's `latest.json` with the two keys `tauri-action` writes for
 * each (`darwin-<arch>` and `darwin-<arch>-app`). `signatures`: the content of the `.sig` by
 * architecture; one that is not there yet is not touched.
 */
export function withMac(json, version, repo, signatures) {
	const packages = MAC_ARCHS.filter((arch) => arch in signatures).map((arch) => ({
		targets: [`darwin-${arch}`, `darwin-${arch}-app`],
		file: macPackage(arch),
		signatureText: signatures[arch],
	}));
	return withPackages(json, version, repo, packages);
}

/** `latest.json` with more packages; the rest (other systems, notes, date) is left alone. */
function withPackages(json, version, repo, packages) {
	const data = JSON.parse(json);
	if (data.version !== version || typeof data.platforms !== "object" || !data.platforms) {
		throw new Error(`latest.json is not the one for ${version}.`);
	}
	for (const { targets, file, signatureText } of packages) {
		const signature = String(signatureText ?? "").trim();
		if (!/^[A-Za-z0-9+/=]{16,}$/.test(signature)) {
			throw new Error(`The signature ${file}.sig is empty or is not base64.`);
		}
		const url = `https://github.com/${repo}/releases/download/v${version}/${file}`;
		for (const target of targets) data.platforms[target] = { signature, url };
	}
	return `${JSON.stringify(data, null, 2)}\n`;
}

/**
 * Whether GitHub cancelled a job because it had no machine for it, from the messages of its
 * annotations. A job cancelled by hand while queued looks the same in the run (`cancelled`, without
 * steps), and that one must not be started again: only the message tells them apart.
 */
export function hadNoRunner(messages) {
	return (Array.isArray(messages) ? messages : []).some((m) =>
		/not acquired by runner/i.test(String(m)),
	);
}

/** How a job ends when it counts as failed in `gh run view --json jobs`. */
const FAILED = new Set(["failure", "cancelled", "timed_out", "startup_failure", "action_required"]);

/** The failed jobs of a run (the `jobs` of `gh run view <id> --json jobs`). */
export function failedJobs(jobs) {
	return (Array.isArray(jobs) ? jobs : []).filter((j) =>
		FAILED.has(String(j?.conclusion ?? "").toLowerCase()),
	);
}

/**
 * Which jobs of a `release.yml` run have failed (the `jobs` of `gh run view <id> --json jobs`):
 * the desktop ones (`build (…)`) by name, and whether the Android one (`android`) failed. A skipped
 * one (`skipped`, e.g. `android` because a `build` failed) does not count as a failure.
 */
export function releaseFailures(jobs) {
	const failed = failedJobs(jobs);
	const isAndroid = (j) => String(j?.name ?? "").trim() === "android";
	return {
		desktop: failed.filter((j) => !isAndroid(j)).map((j) => String(j?.name ?? "?")),
		android: failed.some(isAndroid),
	};
}
