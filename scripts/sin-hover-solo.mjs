#!/usr/bin/env node
/**
 * Fails if any `.ts`/`.tsx` in `src/` listens to something that only exists with
 * the mouse (enter, leave, hover, right click) without saying how it is done
 * with a finger.
 *
 * What is watched: the props `onMouseEnter`, `onPointerEnter`, `onMouseLeave`,
 * `onPointerLeave`, `onMouseOver`, `onPointerOver` and `onContextMenu`, and the
 * `addEventListener` of `mouseenter`, `pointerenter`, `mouseover`,
 * `pointerover` and `contextmenu`.
 *
 * 🛑 Why: on a touch screen there is no "mouse over" and no right click, and
 * what only appeared that way became unreachable (mobile plan, 2026-11-02).
 * Each use carries, on its line or in the three before it, a
 * `// touch: …` comment (or `{/* touch: … *​/}`) saying how you get there with
 * a finger (long press, a tap, a "⋯" button…). While it is not done, the
 * comment says "pendiente de M3.x".
 *
 * `components/ui/` and `components/native-tooltips.tsx` are not checked: they are
 * read only (inherited from judlex). The latter listens to `pointerover` on the
 * whole document for the `title`s: with a finger there is no tooltip, and the
 * name of an icon button shows up on long press (`components/touch-labels.tsx`).
 *
 * Usage: `node scripts/sin-hover-solo.mjs` (part of `pnpm check`).
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const PROP =
	/\b(onMouseEnter|onPointerEnter|onMouseLeave|onPointerLeave|onMouseOver|onPointerOver|onContextMenu)\b\s*[=:]/;
const LISTENER =
	/addEventListener\(\s*["'`](mouseenter|pointerenter|mouseover|pointerover|contextmenu)["'`]/;
const MARKER = /touch:/;

const READ_ONLY = new Set([join("components", "native-tooltips.tsx")]);

function* sourceFiles(dir) {
	for (const name of readdirSync(dir)) {
		const path = join(dir, name);
		if (statSync(path).isDirectory()) {
			if (name === "__tests__" || name === "bindings" || path.endsWith(join("components", "ui")))
				continue;
			yield* sourceFiles(path);
		} else if (
			/\.tsx?$/.test(path) &&
			!/\.test\.tsx?$/.test(path) &&
			![...READ_ONLY].some((x) => path.endsWith(x))
		) {
			yield path;
		}
	}
}

/** The (1-based) lines that listen to something mouse-only and do not say how it is done with a finger. */
export function unmarkedLines(text) {
	const lines = text.split("\n");
	const bad = [];
	lines.forEach((l, i) => {
		const t = l.trim();
		if (t.startsWith("//") || t.startsWith("*") || t.startsWith("/*")) return;
		if (!PROP.test(l) && !LISTENER.test(l)) return;
		const from = Math.max(0, i - 3);
		if (lines.slice(from, i + 1).some((x) => MARKER.test(x))) return;
		bad.push(i + 1);
	});
	return bad;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	let failures = 0;
	for (const f of sourceFiles(join(ROOT, "src"))) {
		for (const n of unmarkedLines(readFileSync(f, "utf8"))) {
			console.error(
				`${relative(ROOT, f)}:${n}  mouse only: missing «// touch: …» (how it is done with a finger)`,
			);
			failures++;
		}
	}
	if (failures) {
		console.error(
			`\n${failures} place(s) that only work with the mouse. See scripts/sin-hover-solo.mjs.`,
		);
		process.exit(1);
	}
}
