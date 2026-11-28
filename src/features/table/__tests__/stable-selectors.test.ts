import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

/** Todos los ficheros de `src/features/table` que no son tests. */
function listFiles(dir: string): string[] {
	return readdirSync(dir).flatMap((f) => {
		const path = join(dir, f);
		if (statSync(path).isDirectory()) return f === "__tests__" ? [] : listFiles(path);
		return /\.(ts|tsx)$/.test(f) ? [path] : [];
	});
}

/**
 * 🛑 Un selector del store que devuelve un array u objeto **nuevo** en cada
 * lectura (`filter`, `map`, `Object.values`, un literal) hace que React entre en
 * bucle («Maximum update depth exceeded») y la pantalla caiga. Se devuelve lo
 * que ya está en el store (o `NINGUNA`, o `useShallow`) y se calcula fuera.
 */
const UNSTABLE_SELECTOR =
	/use(?:Mesa|Pantalla|Vivo|Ui|Red)\(\s*\(?\w*\)?\s*=>\s*(?:\[|Object\.(?:values|entries|keys)\(|[\w.?]+\??\.(?:filter|map|slice|flatMap)\()/;

describe("selectores del store", () => {
	it("ninguno devuelve un array nuevo en cada lectura", () => {
		const bad = listFiles("src/features/table").filter((f) =>
			UNSTABLE_SELECTOR.test(readFileSync(f, "utf8").replace(/\n\s*/g, " ")),
		);
		expect(bad).toEqual([]);
	});
});
