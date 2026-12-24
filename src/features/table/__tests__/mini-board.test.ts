import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { PlayerView } from "@/bindings/PlayerView";
import { EMPTY_TABLE, type Table } from "@/stores/table-store";
import { miniData, sameMiniData } from "../mini-board";
import { sameList } from "../slow-store";

const player = (id: number, part: Partial<PlayerView> = {}): PlayerView =>
	({
		id,
		name: `J${id}`,
		color: "#fff",
		team: null,
		life: 40,
		eliminated: null,
		...part,
	}) as PlayerView;
const card = (id: number, part: Partial<CardView> = {}): CardView =>
	({
		id,
		pos: { x: 100, y: 100 },
		tapped: false,
		attachedTo: null,
		groupedUnder: null,
		...part,
	}) as CardView;

function table(): Pick<Table, "players" | "zones" | "cards" | "general"> {
	return {
		players: { 0: player(0), 1: player(1, { team: 7 }) },
		cards: { 10: card(10), 11: card(11, { tapped: true }) },
		zones: {
			"1:battlefield": {
				zone: { type: "owned", player: 1, zone: "battlefield" },
				cards: [10, 11],
				count: 2,
			},
			"1:hand": { zone: { type: "owned", player: 1, zone: "hand" }, cards: [], count: 5 },
			"1:library": {
				zone: { type: "owned", player: 1, zone: "library" },
				cards: [],
				count: 60,
			},
		},
		general: {
			...(EMPTY_TABLE.general ?? {}),
			turn: { active: 1 },
			teams: [{ id: 7, name: "A", color: "#00f", sharedLife: 30 }],
		},
	} as unknown as Pick<Table, "players" | "zones" | "cards" | "general">;
}

describe("miniData", () => {
	it("extracts the player's battlefield, numbers, turn and team", () => {
		const d = miniData(table(), 1);
		expect(d.j?.name).toBe("J1");
		expect(d.battlefield.map((c) => c.id)).toEqual([10, 11]);
		expect(d.hand).toBe(5);
		expect(d.library).toBe(60);
		expect(d.isActive).toBe(true);
		expect(d.team?.sharedLife).toBe(30);
	});

	it("a player with nothing has everything at zero", () => {
		const d = miniData(table(), 0);
		expect(d.battlefield).toEqual([]);
		expect(d.hand).toBe(0);
		expect(d.isActive).toBe(false);
		expect(d.team).toBeUndefined();
	});

	it("for graveyard, exile and command, the top card (the last one) and how many there are", () => {
		const m = table();
		m.cards[20] = card(20);
		m.cards[21] = card(21);
		m.cards[30] = card(30);
		Object.assign(m.zones, {
			"1:graveyard": {
				zone: { type: "owned", player: 1, zone: "graveyard" },
				cards: [20, 21],
				count: 2,
			},
			"1:command": { zone: { type: "owned", player: 1, zone: "command" }, cards: [30], count: 1 },
		});
		const d = miniData(m, 1);
		expect(d.graveyard.card?.id).toBe(21);
		expect(d.graveyard.n).toBe(2);
		expect(d.command.card?.id).toBe(30);
		expect(d.exile).toEqual({ card: null, n: 0 });
	});

	it("ignores battlefield cards that are not on the table", () => {
		const m = table();
		delete m.cards[11];
		expect(miniData(m, 1).battlefield.map((c) => c.id)).toEqual([10]);
	});
});

describe("sameMiniData", () => {
	it("the same thing read twice does not repaint", () => {
		const m = table();
		expect(sameMiniData(miniData(m, 1), miniData(m, 1))).toBe(true);
	});

	it("repaints if a battlefield card, the life or a zone count changes", () => {
		const m = table();
		const before = miniData(m, 1);
		const withCard = { ...m, cards: { ...m.cards, 10: card(10, { tapped: true }) } };
		expect(sameMiniData(before, miniData(withCard, 1))).toBe(false);
		const withLife = { ...m, players: { ...m.players, 1: player(1, { life: 39, team: 7 }) } };
		expect(sameMiniData(before, miniData(withLife, 1))).toBe(false);
		const withHand = {
			...m,
			zones: { ...m.zones, "1:hand": { ...m.zones["1:hand"], count: 6 } },
		};
		expect(sameMiniData(before, miniData(withHand, 1))).toBe(false);
	});

	it("does not repaint for what changes elsewhere on the table", () => {
		const m = table();
		const before = miniData(m, 1);
		const other = { ...m, cards: { ...m.cards, 99: card(99) } };
		expect(sameMiniData(before, miniData(other, 1))).toBe(true);
	});
});

describe("sameList", () => {
	it("compares by identity element by element", () => {
		const a = {};
		expect(sameList([a], [a])).toBe(true);
		expect(sameList([a], [{}])).toBe(false);
		expect(sameList([a], [a, a])).toBe(false);
	});
});

describe("the hand in the miniature", () => {
	it("counts the visible cards (a teammate's hand) apart from the total", () => {
		const m = table();
		m.zones["1:hand"] = {
			zone: { type: "owned", player: 1, zone: "hand" },
			cards: [10],
			count: 5,
		} as (typeof m.zones)[string];
		const d = miniData(m, 1);
		expect(d.hand).toBe(5);
		expect(d.handView.map((c) => c?.id)).toEqual([10]);
	});

	it("of an opponent's hand it only knows how many: all card backs", () => {
		const d = miniData(table(), 1);
		expect(d.hand).toBe(5);
		expect(d.handView).toEqual([]);
	});

	it("of an opponent's hand, the card shown to everyone is seen in its place", () => {
		const m = table();
		m.zones["1:hand"] = {
			zone: { type: "owned", player: 1, zone: "hand" },
			cards: null,
			count: 5,
			visible: [[2, 10]],
		};
		const d = miniData(m, 1);
		expect(d.hand).toBe(5);
		expect(d.handView.map((c) => c?.id)).toEqual([undefined, undefined, 10]);
	});

	it("two reads with different visible cards are not equal", () => {
		const a = miniData(table(), 1);
		const m = table();
		m.zones["1:hand"] = {
			zone: { type: "owned", player: 1, zone: "hand" },
			cards: [10],
			count: 5,
		} as (typeof m.zones)[string];
		expect(sameMiniData(a, miniData(m, 1))).toBe(false);
	});
});
