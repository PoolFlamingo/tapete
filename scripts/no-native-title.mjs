#!/usr/bin/env node
/**
 * Fails if any `.tsx` in `src/` puts a `title` on an HTML TAG (`button`,
 * `p`, `span`, `div`…). The text shown on mouse hover ALWAYS goes with the
 * `Tooltip` of `components/ui/tooltip.tsx`, or with `WithTooltip`.
 *
 * 🛑 Why it is an error and not a warning: in the Linux window the native
 * `title` is painted by GTK with the system colors, and it looks like it belongs
 * to another application. All of them were swept by hand and the next day there
 * were already four new ones (Pablo, 2026-09-26). `native-tooltips.tsx` converts
 * them at runtime if one slips through anyway; this is so that they do not.
 *
 * It looks at the lowercase tags and at the components in `PASS_TO_DOM`, which
 * leave the `title` on their tag: `<SettingCard title=…>` or
 * `<ConfirmDialog title=…>` are props of a component of ours and paint nothing
 * native. Exception: `iframe`/`frame`, where `title` is the accessible name of
 * the frame, not a tooltip.
 *
 * Usage: `node scripts/sin-title-nativo.mjs` (part of `pnpm check` and of the
 * pre-commit).
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const EXCEPTIONS = new Set(["iframe", "frame"]);
/**
 * Components of ours that pass their props as they are to an HTML tag: a
 * `title=` on them ends up just as native. `<TableCell title=…>` in the CSV
 * viewer slipped in this way (review of 2026-10-01 to 2026-10-05), because the
 * first version only looked at lowercase tags.
 */
const PASS_TO_DOM = new Set([
	"Table",
	"TableHeader",
	"TableBody",
	"TableRow",
	"TableHead",
	"TableCell",
	"TableCaption",
	"Badge",
	"Label",
	// The house one passes its props to the `<button>`: a `title` on it reached the
	// DOM natively and this script did not see it (audit of 2026-10-06, COM-D-11).
	"Button",
]);

function* sourceFiles(dir) {
	for (const name of readdirSync(dir)) {
		const path = join(dir, name);
		if (statSync(path).isDirectory()) yield* sourceFiles(path);
		else if (path.endsWith(".tsx")) yield path;
	}
}

/**
 * The top-level attributes of each lowercase tag: what lies between `<tag` and
 * its `>`, skipping what is inside braces (an expression may contain `=>` or
 * nested JSX) and inside quotes.
 */
function* tags(src) {
	const start = /<([A-Za-z][A-Za-z0-9-]*)(?=[\s/>])/g;
	for (let m = start.exec(src); m; m = start.exec(src)) {
		let depth = 0;
		let quote = null;
		let flat = "";
		let j = m.index + m[0].length;
		for (; j < src.length; j++) {
			const c = src[j];
			if (quote) {
				if (c === quote) quote = null;
				if (depth === 0) flat += c;
				continue;
			}
			if (c === "{") depth++;
			else if (c === "}") depth--;
			else if (depth === 0 && (c === '"' || c === "'")) quote = c;
			else if (depth === 0 && c === ">") break;
			if (depth === 0 && c !== "}") flat += c;
		}
		yield { tag: m[1], index: m.index, attributes: flat };
	}
}

const failures = [];
for (const file of sourceFiles(join(ROOT, "src"))) {
	const src = readFileSync(file, "utf8");
	for (const { tag, index, attributes } of tags(src)) {
		if (EXCEPTIONS.has(tag)) continue;
		if (/^[A-Z]/.test(tag) && !PASS_TO_DOM.has(tag)) continue;
		if (!/(^|\s)title\s*=/.test(attributes)) continue;
		const line = src.slice(0, index).split("\n").length;
		failures.push(`${relative(ROOT, file)}:${line}  <${tag} title=…>`);
	}
}

if (failures.length > 0) {
	console.error(
		`\x1b[31m✖ ${failures.length} native \`title\`(s). Hover text goes with <Tooltip> (components/ui/tooltip.tsx) or <WithTooltip>, never with title=.\x1b[0m`,
	);
	for (const f of failures) console.error(`   · ${f}`);
	process.exit(1);
}
console.log("\x1b[32m✓ No native `title` in src/.\x1b[0m");
