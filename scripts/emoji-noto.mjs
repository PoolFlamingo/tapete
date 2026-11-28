#!/usr/bin/env node
// Copies to `src/assets/emoji/` the Noto Color Emoji SVGs that the interface uses.
//
//   node scripts/emoji-noto.mjs                        # the flags of src/lib/languages.ts
//   node scripts/emoji-noto.mjs 😀 ✨                   # these emoji too
//   node scripts/emoji-noto.mjs --desde <clone> …      # from a local clone, offline
//
// Always from the same commit of `googlefonts/noto-emoji`: the flags from
// `third_party/region-flags/waved-svg/` (public domain) and the rest from
// `2D/svg/` (Apache 2.0). Writes `sources.json` with the commit and the SHA-256
// of each file, to know where each one came from. Existing ones are not deleted.
//
// An SVG larger than 64 KB (the flag of Spain weighs 415 KB because of its coat
// of arms) is stored as a 128 px wide PNG, run through Inkscape: in the
// interface it is shown at 1em and the detail is not visible. `inkscape` is
// needed in the PATH.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const COMMIT = "e20cbc2bbec1926686be9f9bee7d1d2cfa1fea0e";
const ROOT = fileURLToPath(new URL("..", import.meta.url));
const TARGET = join(ROOT, "src/assets/emoji");
const MAX_SVG = 64 * 1024;

/** The Noto file name: the code points without the variation selector. */
export function notoName(emoji) {
	return `emoji_u${[...emoji]
		.map((c) => c.codePointAt(0))
		.filter((p) => p !== 0xfe0f)
		.map((p) => p.toString(16).padStart(4, "0"))
		.join("_")}.svg`;
}

/** Two country letters → its flag (the two regional indicators). */
export function flag(country) {
	return [...country.toUpperCase()]
		.map((c) => String.fromCodePoint(0x1f1e6 + c.charCodeAt(0) - 65))
		.join("");
}

const isFlag = (emoji) =>
	[...emoji].every((c) => (c.codePointAt(0) ?? 0) >= 0x1f1e6 && (c.codePointAt(0) ?? 0) <= 0x1f1ff);

async function countries() {
	const js = ts.transpileModule(readFileSync(join(ROOT, "src/lib/languages.ts"), "utf8"), {
		compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
	}).outputText;
	const { LANGUAGES } = await import(
		`data:text/javascript;base64,${Buffer.from(js).toString("base64")}`
	);
	return LANGUAGES.map((i) => i.country);
}

async function read(path, from) {
	if (from) return readFileSync(join(from, path));
	const r = await fetch(
		`https://raw.githubusercontent.com/googlefonts/noto-emoji/${COMMIT}/${path}`,
	);
	if (!r.ok) throw new Error(`${path}: HTTP ${r.status}`);
	return Buffer.from(await r.arrayBuffer());
}

async function main() {
	const args = process.argv.slice(2);
	const i = args.indexOf("--desde");
	const from = i >= 0 ? args.splice(i, 2)[1] : null;
	const emoji = [...(await countries()).map(flag), ...args];
	mkdirSync(TARGET, { recursive: true });
	const indexFile = join(TARGET, "sources.json");
	const sources = existsSync(indexFile)
		? JSON.parse(readFileSync(indexFile, "utf8"))
		: { commit: COMMIT, ficheros: {} };
	if (sources.commit !== COMMIT)
		throw new Error(`sources.json is from another commit (${sources.commit})`);
	for (const e of emoji) {
		const name = notoName(e);
		const path = isFlag(e) ? `third_party/region-flags/waved-svg/${name}` : `2D/svg/${name}`;
		const data = await read(path, from);
		const sha256 = createHash("sha256").update(data).digest("hex");
		let file = name;
		if (data.length > MAX_SVG) {
			file = name.replace(/\.svg$/, ".png");
			const svg = join(TARGET, name);
			writeFileSync(svg, data);
			execFileSync("inkscape", [svg, "-w", "128", "-o", join(TARGET, file)], {
				stdio: "ignore",
			});
			rmSync(svg);
		} else writeFileSync(join(TARGET, file), data);
		delete sources.ficheros[file === name ? name.replace(/\.svg$/, ".png") : name];
		sources.ficheros[file] = {
			ruta: path,
			sha256,
			...(file !== name ? { png: "128 px, Inkscape" } : {}),
		};
		console.log(`✓ ${e}  ${file}  ${readFileSync(join(TARGET, file)).length} B`);
	}
	sources.ficheros = Object.fromEntries(
		Object.entries(sources.ficheros).sort(([a], [b]) => a.localeCompare(b)),
	);
	writeFileSync(indexFile, `${JSON.stringify(sources, null, "\t")}\n`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) await main();
