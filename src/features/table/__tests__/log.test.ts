import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import type { CardView } from "@/bindings/CardView";
import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";
import { ACTION_CATEGORIES, CHANGE_CATEGORIES, eventCategory } from "../event-categories";
import { eventText, PHRASES, textParts } from "../event-texts";
import { cardToStack, turnDuration } from "../log-logic";

const t = (source: string, vars?: Record<string, string | number>) =>
	source.replace(/\{(\w+)\}/g, (_, k: string) => String(vars?.[k] ?? `{${k}}`));

const ev = (seq: number, tMs: number, change: Change): Event => ({
	seq,
	tMs,
	actor: { type: "player", id: 0 },
	change: change,
});
const action = (seq: number, tMs: number, a: Action) => ev(seq, tMs, { type: "action", action: a });

describe("categories and phrases", () => {
	it("each action has a phrase and a category (and vice versa)", () => {
		expect(Object.keys(ACTION_CATEGORIES).sort()).toEqual(Object.keys(PHRASES).sort());
	});
	it("each kind of change has a category or the action gives it", () => {
		expect(Object.keys(CHANGE_CATEGORIES).sort()).toEqual(
			["action", "dice", "planarDie", "coins", "restore", "sparring"].sort(),
		);
	});
	it("another game is not «undo»", () => {
		expect(eventCategory(ev(1, 0, { type: "restore", undone: null }))).toBe("end");
		expect(eventCategory(ev(1, 0, { type: "restore", undone: 3 }))).toBe("undo");
		expect(eventCategory(action(1, 0, { type: "draw", n: 1 }))).toBe("library");
	});
});

describe("commander cast count lines", () => {
	const table = {
		cards: { 7: { origin: { name: "Atraxa" } } },
		players: { 0: { name: "Ana" } },
	} as never;
	it("name the commander", () => {
		for (const a of [
			{ type: "castCount", commander: 7, delta: 1 },
			{ type: "noExtraCost", commander: 7, value: true },
		] satisfies Action[]) {
			const line = eventText(action(1, 0, a), table, t);
			expect(line).toContain("Atraxa");
			expect(line).not.toContain("{");
		}
	});
	it("with the shared tax, the count belongs to all: only the tax changes", () => {
		const shared = {
			cards: { 7: { owner: 0, origin: { name: "Frodo" } } },
			players: { 0: { name: "Ana", sharesTax: true } },
		} as never;
		const count = eventText(action(1, 0, { type: "castCount", commander: 7, delta: 1 }), shared, t);
		const tax = eventText(
			action(1, 0, { type: "noExtraCost", commander: 7, value: true }),
			shared,
			t,
		);
		expect(count).toBe(tax);
	});
});

describe("turnDuration", () => {
	const entries = [
		action(0, 1_000, { type: "mulligan" }),
		action(1, 11_000, { type: "passTurn" }),
		action(2, 20_000, { type: "draw", n: 1 }),
		action(3, 62_000, { type: "passTurn" }),
	];
	it("counts from the previous turn or from the start", () => {
		expect(turnDuration(entries, 1)).toBe(10_000);
		expect(turnDuration(entries, 3)).toBe(51_000);
		expect(turnDuration(entries, 2)).toBeNull();
	});
	it("without the start in the list it is unknown", () => {
		expect(turnDuration(entries.slice(2, 4), 1)).toBeNull();
		expect(turnDuration(entries.slice(2, 4), 0)).toBeNull();
	});
	it("another game restarts the count", () => {
		const r = [
			action(5, 100, { type: "passTurn" }),
			ev(6, 5_000, { type: "restore", undone: null }),
			action(7, 9_000, { type: "passTurn" }),
		];
		expect(turnDuration(r, 2)).toBe(4_000);
	});
});

describe("cardToStack", () => {
	const handleMove = (id: number, zone: "battlefield" | "hand"): Action => ({
		type: "move",
		cards: [id],
		to: { zone: { type: "owned", zone: zone }, player: null, position: { type: "top" } } as never,
		how: null,
	});
	const onBattlefield = { zone: { type: "owned", player: 0, zone: "battlefield" } } as CardView;
	it("only a card that was put onto the battlefield and is still there", () => {
		const entries = [
			action(1, 0, handleMove(7, "battlefield")),
			action(2, 0, handleMove(8, "hand")),
		];
		expect(cardToStack(entries, 0, { 7: onBattlefield, 8: onBattlefield })).toBe(7);
		expect(cardToStack(entries, 1, { 7: onBattlefield, 8: onBattlefield })).toBeNull();
		expect(cardToStack(entries, 0, {})).toBeNull();
	});
	it("only in the last lines", () => {
		const entries = Array.from({ length: 20 }, (_, i) =>
			action(i, 0, handleMove(7, "battlefield")),
		);
		expect(cardToStack(entries, 0, { 7: onBattlefield })).toBeNull();
		expect(cardToStack(entries, 19, { 7: onBattlefield })).toBe(7);
	});
});

describe("texts in parts", () => {
	const cards = { 7: { origin: { name: "Sol Ring" } } } as unknown as Record<number, CardView>;
	const players = { 0: { name: "Ana" } } as never;
	it("the card name comes out as a separate part", () => {
		const e = action(1, 0, { type: "attach", card: 7, to: 3 } as never);
		const text = eventText(e, { cards: cards, players: players }, t, true);
		expect(textParts(text)).toEqual(["Ana attaches ", { card: 7, name: "Sol Ring" }]);
		expect(eventText(e, { cards: cards, players: players }, t)).toBe("Ana attaches Sol Ring");
	});
	it("what is hidden is still «a card»", () => {
		const e = action(1, 0, { type: "attach", card: 9, to: 3 } as never);
		expect(eventText(e, { cards: cards, players: players }, t, true)).toBe("Ana attaches a card");
	});
	it("a pile split between targets says how many go to each one", () => {
		const e = action(1, 0, {
			type: "attackFromPile",
			pile: 7,
			parts: [
				[{ type: "player", id: 0 }, 2],
				[{ type: "otherGhost", id: 0 }, 1],
			],
			tap: true,
		});
		expect(eventText(e, { cards: cards, players: players }, t)).toBe(
			"Ana splits the attack of Sol Ring: Ana ×2, Ghost 2 ×1",
		);
	});
	it("the ghost's card comes out as a separate part, along with those on the table", () => {
		const e = ev(1, 0, {
			type: "sparring",
			reaction: {
				id: 1,
				kind: "counterSpell",
				target: [7],
				card: { name: "Counterspell", scryfallId: "x", cost: "{U}{U}" },
				exiles: false,
				reason: { key: "counterSpell", params: {} },
				base: [],
			},
		} as unknown as Change);
		const text = eventText(e, { cards: cards, players: players }, t, true);
		expect(textParts(text)).toEqual([
			"The ghost counters ",
			{ card: 7, name: "Sol Ring" },
			" with ",
			{ ghost: "Counterspell" },
		]);
		expect(eventText(e, { cards: cards, players: players }, t)).toBe(
			"The ghost counters Sol Ring with Counterspell",
		);
	});
	it("passing the turn says how long it took", () => {
		const e = action(1, 0, { type: "passTurn" });
		expect(eventText(e, { cards: cards, players: players }, t, false, "00:51")).toBe(
			"Ana passes the turn after 00:51",
		);
	});
});
