import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { LoyaltyAbility } from "@/bindings/LoyaltyAbility";
import type { LoyaltyText } from "@/bindings/LoyaltyText";
import { jaceOf } from "../loyalty/empower";
import {
	abilitiesOf,
	canPay,
	costText,
	doneText,
	hasLoyalty,
	loyaltyTargets,
	stepText,
	waits,
} from "../loyalty/logic";

const t = (s: string, vars?: Record<string, string | number>) =>
	s.replace(/\{(\w+)\}/g, (_, k) => String(vars?.[k] ?? `{${k}}`));

const ability = (cost: number | null, face = 0): LoyaltyAbility => ({
	face,
	cost,
	text: "Something.",
	does: [],
	byHand: null,
});

function card(id: number, kind: string, text: LoyaltyText | null, rest = {}): CardView {
	return {
		id,
		controller: 0,
		face: 0,
		faceDown: false,
		phasedOut: false,
		counters: {},
		zone: { type: "owned", player: 0, zone: "battlefield" },
		origin: { name: `Card ${id}`, info: { kind, loyaltyText: text ?? undefined } },
		...rest,
	} as unknown as CardView;
}

const table = (...cards: CardView[]) => Object.fromEntries(cards.map((c) => [c.id, c]));
const nahiri = (rest = {}) =>
	card(
		1,
		"Legendary Planeswalker — Nahiri",
		{ own: [ability(2), ability(-2)], given: [], surviveAtZero: false },
		{
			counters: { loyalty: 3 },
			...rest,
		},
	);
const lurker = (rest = {}) =>
	card(2, "Creature — Horror", { own: [], given: [ability(2)], surviveAtZero: true }, rest);

describe("the loyalty of a planeswalker", () => {
	it("has its own abilities and the ones its controller's cards give", () => {
		const c = nahiri();
		const from = (...others: CardView[]) =>
			abilitiesOf(c, table(c, ...others)).map((u) => [u.from.id, u.ability.cost]);
		expect(from()).toEqual([
			[1, 2],
			[1, -2],
		]);
		expect(from(lurker())).toContainEqual([2, 2]);
		for (const off of [
			{ controller: 1 },
			{ faceDown: true },
			{ phasedOut: true },
			{ zone: { type: "owned", player: 0, zone: "graveyard" } },
		])
			expect(from(lurker(off))).toHaveLength(2);
		// A creature gets none, not even the one that gives it.
		expect(abilitiesOf(lurker(), table(lurker()))).toEqual([]);
	});

	it("has only those of the face it shows", () => {
		const text = { own: [ability(1, 1)], given: [], surviveAtZero: false };
		const kind = "Legendary Creature — Human // Legendary Planeswalker — Liliana";
		const [front, back] = [card(1, kind, text), card(1, kind, text, { face: 1 })];
		expect(hasLoyalty(front)).toBe(false);
		expect(abilitiesOf(front, table(front))).toEqual([]);
		expect(abilitiesOf(back, table(back))).toHaveLength(1);
	});

	it("is used once per turn, in one's own, and paying the cost", () => {
		expect(waits(nahiri(), 0)).toBeNull();
		expect(waits(nahiri({ loyaltyUsed: true }), 0)).toBe("used");
		expect(waits(nahiri(), 1)).toBe("turn");
		expect(canPay(nahiri(), -3)).toBe(true);
		expect(canPay(nahiri(), -4)).toBe(false);
		expect(canPay(nahiri({ counters: {} }), null)).toBe(false);
		expect(canPay(nahiri({ counters: {} }), 2)).toBe(true);
	});

	it("by hand changes only what has loyalty, and never below 0", () => {
		const cards = table(nahiri(), lurker(), card(3, "Planeswalker — Jace", null));
		expect(loyaltyTargets([1, 2, 3], cards, 1)).toEqual([1, 3]);
		expect(loyaltyTargets([1, 2, 3], cards, -1)).toEqual([1]);
	});

	it("says what it costs and what it does", () => {
		expect([2, -3, 0, null].map(costText)).toEqual(["+2", "−3", "0", "−X"]);
		const token = {
			name: "Kor Soldier",
			kind: "Token Creature — Kor Soldier",
			power: "1",
			toughness: "1",
			colors: ["W"],
			keywords: [],
			scryfallId: null,
		};
		expect(stepText({ type: "token", n: 1, token }, [], t)).toBe("Kor Soldier 1/1");
		expect(stepText({ type: "token", n: null, token }, [], t)).toBe("X × Kor Soldier 1/1");
		expect(stepText({ type: "opponentsLose", n: 1 }, [], t)).toBe("Each opponent loses 1 life");
		expect(doneText({ type: "life", player: 0, delta: -2 }, {}, t)).toBe("Lose 2 life");
	});

	it("empowers the Jace token with the most loyalty, and no other Jace", () => {
		const kind = "Token Planeswalker — Jace";
		const jace = (id: number, loyalty: number, rest = {}) =>
			card(id, kind, null, { isToken: true, counters: { loyalty }, ...rest });
		const of = (...cards: CardView[]) => jaceOf(table(...cards), 0)?.id ?? null;
		expect(of(jace(1, 2), jace(2, 5), jace(3, 1))).toBe(2);
		// The card itself is no token, and somebody else's does not count.
		expect(of(jace(1, 2, { isToken: false }), jace(2, 2, { controller: 1 }))).toBeNull();
		expect(of(jace(1, 2, { faceDown: true }), jace(2, 2, { phasedOut: true }))).toBeNull();
		const gone = { zone: { type: "owned", player: 0, zone: "graveyard" } };
		expect(of(jace(1, 2, gone))).toBeNull();
		expect(stepText({ type: "empower", n: null }, [], t)).toBe("Empower Jace X");
		const made = {
			type: "createToken",
			from: { type: "card", origin: { name: "Jace", info: { kind, loyalty: "2" } } },
			amount: 1,
			pile: false,
			pos: null,
		} as unknown as Parameters<typeof doneText>[0];
		expect(doneText(made, {}, t)).toBe("Empower Jace 2");
		expect(doneText({ type: "counter", cards: [1], kind: "loyalty", delta: 3 }, {}, t)).toBe(
			"Empower Jace 3",
		);
	});
});
