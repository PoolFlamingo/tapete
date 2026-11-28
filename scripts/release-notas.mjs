// What `release.mjs` does without git or gh: reading the options and preparing the release text.
// Kept apart so that it can be tested (vitest).

/** The text the `release.yml` workflow always puts; it goes at the end of the notes. */
export const TEXTO_FIJO =
	"Instaladores de Tapete (https://tapete.zodhub.app). Sin firma de código: ver el README.";

export const USO =
	"Usage: pnpm release <patch|minor|major|X.Y.Z> [--dry] [--publicar]\n" +
	'                    [--notas "text" | --notas-fichero PATH | --sin-notas]';

export class ErrorDeUso extends Error {}

/** The command line options. Those that carry a value take it from the next argument. */
export function leerArgs(argv) {
	const r = {
		tipo: undefined,
		dry: false,
		publicarYa: false,
		notas: undefined,
		notasFichero: undefined,
		sinNotas: false,
	};
	for (let i = 0; i < argv.length; i++) {
		const arg = argv[i];
		const value = () => {
			const v = argv[++i];
			if (v === undefined || v.startsWith("--")) throw new ErrorDeUso(`Missing value for ${arg}.`);
			return v;
		};
		if (arg === "--dry") r.dry = true;
		else if (arg === "--publicar") r.publicarYa = true;
		else if (arg === "--sin-notas") r.sinNotas = true;
		else if (arg === "--notas") r.notas = value();
		else if (arg === "--notas-fichero") r.notasFichero = value();
		else if (arg.startsWith("--")) throw new ErrorDeUso(`Unknown option ${arg}.`);
		else if (r.tipo === undefined) r.tipo = arg;
		else throw new ErrorDeUso(`Unexpected "${arg}".`);
	}
	const sources = [r.notas !== undefined, r.notasFichero !== undefined, r.sinNotas];
	if (sources.filter(Boolean).length > 1) {
		throw new ErrorDeUso("Choose only one: --notas, --notas-fichero or --sin-notas.");
	}
	return r;
}

/** Removes the `<!-- … -->` comments (the template ones) and the surrounding whitespace. */
export function limpiarNotas(text) {
	return text
		.replace(/<!--[\s\S]*?-->/g, "")
		.replace(/\n{3,}/g, "\n\n")
		.trim();
}

/** What is opened in the editor when the notes are not passed. */
export function plantilla(version, commits) {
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
export function componer(notes) {
	const clean = limpiarNotas(notes);
	return clean ? `${clean}\n\n${TEXTO_FIJO}\n` : `${TEXTO_FIJO}\n`;
}

/**
 * The updater's `latest.json` with the real notes: the workflow puts the fixed text in it, which
 * says nothing inside the app. Without notes, empty. Fails if it is not the `latest.json` of the
 * expected version.
 */
export function notasDelActualizador(json, version, notes) {
	const data = JSON.parse(json);
	if (data.version !== version || typeof data.platforms !== "object" || !data.platforms) {
		throw new Error(`latest.json is not the one for ${version}.`);
	}
	data.notes = notes === null ? "" : limpiarNotas(notes);
	return `${JSON.stringify(data, null, 2)}\n`;
}

/** The Android APK that the `android` job of `release.yml` uploads (arm64 only). */
export function nombreApk(version) {
	return `Tapete_${version}_android-arm64.apk`;
}

/** The `latest.json` key for the APK: `android-<architecture>` (`.target(…)` in `updater.rs`). */
export const OBJETIVO_ANDROID = "android-aarch64";

/**
 * Adds the Android APK entry (`android-aarch64`) to the updater's `latest.json`, with its URL and
 * the updater signature (the content of its `.sig`). The workflow's `android` job does not touch
 * `latest.json` (the desktop ones rewrite it in parallel): this script does it at the end. What is
 * already there (desktop, notes, date) is left alone. Fails if it is not the `latest.json` of the
 * expected version or if the signature is empty.
 */
export function conAndroid(json, version, repo, signatureText) {
	const data = JSON.parse(json);
	if (data.version !== version || typeof data.platforms !== "object" || !data.platforms) {
		throw new Error(`latest.json is not the one for ${version}.`);
	}
	const signature = String(signatureText ?? "").trim();
	if (!/^[A-Za-z0-9+/=]{16,}$/.test(signature)) {
		throw new Error(`The APK signature (${nombreApk(version)}.sig) is empty or is not base64.`);
	}
	data.platforms[OBJETIVO_ANDROID] = {
		signature,
		url: `https://github.com/${repo}/releases/download/v${version}/${nombreApk(version)}`,
	};
	return `${JSON.stringify(data, null, 2)}\n`;
}

/** How a job ends when it counts as failed in `gh run view --json jobs`. */
const FAILED = new Set(["failure", "cancelled", "timed_out", "startup_failure", "action_required"]);

/**
 * Which jobs of a `release.yml` run have failed (the `jobs` of `gh run view <id> --json jobs`):
 * the desktop ones (`build (…)`) by name, and whether the Android one (`android`) failed. A skipped
 * one (`skipped`, e.g. `android` because a `build` failed) does not count as a failure.
 */
export function fallosDeRelease(jobs) {
	const failed = (Array.isArray(jobs) ? jobs : []).filter((j) =>
		FAILED.has(String(j?.conclusion ?? "").toLowerCase()),
	);
	const isAndroid = (j) => String(j?.name ?? "").trim() === "android";
	return {
		escritorio: failed.filter((j) => !isAndroid(j)).map((j) => String(j?.name ?? "?")),
		android: failed.some(isAndroid),
	};
}
