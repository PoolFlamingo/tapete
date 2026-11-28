import { describe, expect, it } from "vitest";
import type { Explanation } from "@/bindings/Explanation";
import { baseLine, inEnglish, why } from "../sparring/texts";

const t = (source: string, vars?: Record<string, string | number>) =>
	source.replace(/\{(\w+)\}/g, (_, k: string) => String(vars?.[k] ?? `{${k}}`));

// As 4.1 saved them in a game, and as they are named now.
const pairs: [Explanation, Explanation][] = [
	[
		{ key: "reparto", params: { tipo: "contrarrestar", pct: "30" } },
		{ key: "spread", params: { kind: "counterSpell", pct: "30" } },
	],
	[
		{ key: "ritmo", params: { ronda: "4", pct: "72" } },
		{ key: "pace", params: { round: "4", pct: "72" } },
	],
	[
		{ key: "amenaza", params: { carta: "tipo", peso: "1.4" } },
		{ key: "threat", params: { card: "tipo", weight: "1.4" } },
	],
	[
		{ key: "criaturas", params: { n: "3", mult: "2.5" } },
		{ key: "creatures", params: { n: "3", mult: "2.5" } },
	],
	[
		{ key: "intensidad", params: { intensidad: "despiadado" } },
		{ key: "intensity", params: { intensity: "ruthless" } },
	],
	[
		{ key: "probabilidad", params: { pct: "12" } },
		{ key: "chance", params: { pct: "12" } },
	],
	[
		{ key: "modelo", params: {} },
		{ key: "model", params: {} },
	],
];

describe("sparring explanations", () => {
	it("reads those of 4.1 the same as the new ones, leaving card names alone", () => {
		for (const [old, now] of pairs) {
			expect(inEnglish(old)).toEqual(now);
			expect(baseLine(old, t)).toBe(baseLine(now, t));
			expect(baseLine(now, t)).not.toMatch(/\{|undefined/);
		}
		expect(baseLine(pairs[0][0], t)).toBe("Counterspells are 30% of all interaction");
		expect(baseLine(pairs[4][0], t)).toBe("Intensity: Cutthroat");
	});

	it("says why with every number in place", () => {
		const reason = {
			key: "contrarrestar",
			params: { ronda: "4", ritmo: "72", carta: "Sol Ring", peso: "1.4" },
		};
		expect(why(reason, t)).toBe(
			"Round 4 is at 72% of the interaction peak, and Sol Ring weighs 1.4× as a threat.",
		);
		const wipe = { key: "wipe", params: { round: "6", pace: "50", creatures: "3", byHand: "1" } };
		expect(why(wipe, t)).not.toMatch(/\{|undefined/);
	});
});
