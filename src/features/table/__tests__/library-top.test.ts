import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { playsTo, revealedTopCard } from "../library-top";

const card = (id: number, revealed: boolean) => ({ id, revealed: revealed }) as unknown as CardView;

function table(visible: boolean, revealed: boolean, always = false) {
	return {
		players: { 0: { topRevealed: always } },
		zones: { "0:library": { visible: visible ? [[0, 7]] : [] } },
		cards: { 7: card(7, revealed) },
	} as never;
}

describe("the top card of the library", () => {
	it("is shown if it has just been revealed", () => {
		expect(revealedTopCard(table(true, true), 0)?.id).toBe(7);
	});
	it("is shown if playing with the top card revealed", () => {
		expect(revealedTopCard(table(true, false, true), 0)?.id).toBe(7);
	});
	it("looking at it does not show it, nor if it is unknown", () => {
		expect(revealedTopCard(table(true, false), 0)).toBeNull();
		expect(revealedTopCard(table(false, true), 0)).toBeNull();
	});
});

describe("playing it", () => {
	it("a land goes to the battlefield and the rest to the stack, also if it is not known", () => {
		expect(playsTo({ isLand: true })).toBe("battlefield");
		expect(playsTo({ isLand: false })).toBe("stack");
		expect(playsTo(undefined)).toBe("stack");
	});
});
