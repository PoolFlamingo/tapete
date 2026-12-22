import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

function files(dir: string, pattern: RegExp): string[] {
	return readdirSync(dir).flatMap((f) => {
		const path = join(dir, f);
		if (statSync(path).isDirectory()) return f === "__tests__" ? [] : files(path, pattern);
		return pattern.test(f) ? [path] : [];
	});
}

const read = (paths: string[]) => paths.map((p) => readFileSync(p, "utf8")).join("\n");

/**
 * 🛑 An animation whose `@keyframes` does not exist fails in silence: the browser ignores it and
 * nobody notices. The turn notice was left without its own when the keyframes were renamed.
 */
describe("animations by name", () => {
	const css = read(files("src", /\.css$/));
	const defined = new Set([...css.matchAll(/@keyframes\s+([\w-]+)/g)].map((m) => m[1]));
	const code = read(files("src", /\.tsx?$/));
	// `animate-[name_1s…]` and `[animation:name_1s…]`, the two ways Tailwind takes them.
	const used = [...code.matchAll(/(?:animate-\[|\[animation:)([a-z][\w-]*?)_/g)].map((m) => m[1]);

	it("finds the ones that are used", () => {
		expect(used).toContain("turn-notice");
		expect(used.length).toBeGreaterThanOrEqual(5);
	});
	it("every one of them has its keyframes", () => {
		expect(used.filter((name) => !defined.has(name))).toEqual([]);
	});
});
