import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

/** All the files of `src/features/table` that are not tests. */
function listFiles(dir: string): string[] {
	return readdirSync(dir).flatMap((f) => {
		const path = join(dir, f);
		if (statSync(path).isDirectory()) return f === "__tests__" ? [] : listFiles(path);
		return /\.(ts|tsx)$/.test(f) ? [path] : [];
	});
}

/**
 * 🛑 A store selector that returns a **new** array or object on each read
 * (`filter`, `map`, `Object.values`, a literal) makes React loop
 * ("Maximum update depth exceeded") and the screen crashes. Return what is
 * already in the store (or `NONE`, or `useShallow`) and compute outside.
 */
const UNSTABLE_SELECTOR =
	/use(?:Mesa|Pantalla|Vivo|Ui|Red)\(\s*\(?\w*\)?\s*=>\s*(?:\[|Object\.(?:values|entries|keys)\(|[\w.?]+\??\.(?:filter|map|slice|flatMap)\()/;

describe("store selectors", () => {
	it("none returns a new array on each read", () => {
		const bad = listFiles("src/features/table").filter((f) =>
			UNSTABLE_SELECTOR.test(readFileSync(f, "utf8").replace(/\n\s*/g, " ")),
		);
		expect(bad).toEqual([]);
	});
});
