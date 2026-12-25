// @vitest-environment happy-dom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CardId } from "@/bindings/CardId";
import { LanguageProvider } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { PileAttackDialog } from "../dialogs/pile-attack";
import { pileTargets, withPart } from "../pile-attack";

const perform = vi.hoisted(() => vi.fn(async () => true));
vi.mock("../actions", async (original) => ({
	...(await original<typeof import("../actions")>()),
	perform,
}));

const card = (id: number, controller: number, kind: string, o: object = {}) => ({
	id,
	controller,
	amount: 1,
	groupedUnder: null,
	attachedTo: null,
	faceDown: false,
	counters: {},
	keywords: [],
	face: 0,
	zone: { type: "owned", player: controller, zone: "battlefield" },
	pt: { fixed: null, others: [0, 0], untilEndOfTurn: [0, 0] },
	origin: { name: `C${id}`, info: { power: "2", toughness: "2", kind } },
	...o,
});
const player = (id: number, o: object = {}) => ({
	id,
	name: `P${id}`,
	team: null,
	eliminated: null,
	...o,
});

/** Three players (the last one, out) and two ghosts. */
const table = (o: object = {}) =>
	({
		me: 0,
		players: { 0: player(0), 1: player(1), 2: player(2, { eliminated: {} }) },
		variants: { teams: { type: "none" } },
		general: { ghost: {}, extraGhosts: [{}] },
		cards: {
			5: card(5, 0, "Creature", { amount: 4 }),
			6: card(6, 1, "Legendary Planeswalker"),
			7: card(7, 0, "Legendary Planeswalker"),
			8: card(8, 0, "Battle — Siege"),
			9: card(9, 1, "Creature"),
		},
		...o,
	}) as never;

describe("what a pile can be split between", () => {
	it("opponents still playing, ghosts, their planeswalkers and the battles", () => {
		expect(pileTargets(table(), { id: 5, controller: 0 })).toEqual([
			{ type: "player", id: 1 },
			{ type: "ghost" },
			{ type: "otherGhost", id: 0 },
			{ type: "card", id: 6 },
			{ type: "card", id: 8 },
		]);
	});
	it("not the teammates without friendly fire", () => {
		const m = table({
			players: { 0: player(0, { team: 1 }), 1: player(1, { team: 1 }), 2: player(2, { team: 2 }) },
			variants: { teams: { type: "teams", friendlyFire: false } },
			general: null,
		});
		expect(pileTargets(m, { id: 5, controller: 0 })).toEqual([
			{ type: "player", id: 2 },
			{ type: "card", id: 8 },
		]);
	});
	it("among all of them, no more than the pile has", () => {
		expect(withPart([1, 2], 0, 10, 6)).toEqual([4, 2]);
		expect(withPart([1, 2], 1, -10, 6)).toEqual([1, 0]);
	});
});

describe("PileAttackDialog", () => {
	let root: Root;
	let host: HTMLDivElement;
	beforeEach(() => {
		perform.mockClear();
		useTable.setState(table());
		host = document.createElement("div");
		document.body.append(host);
		root = createRoot(host);
		act(() =>
			root.render(
				<LanguageProvider>
					<PileAttackDialog pile={5 as CardId} />
				</LanguageProvider>,
			),
		);
	});
	afterEach(() => {
		act(() => root.unmount());
		host.remove();
	});
	const button = (name: string) =>
		[...document.querySelectorAll("button")].find(
			(b) => b.getAttribute("aria-label") === name || b.textContent === name,
		) as HTMLButtonElement;
	const click = (name: string) => act(() => button(name).click());

	it("sends in one action only the targets that got some", async () => {
		expect(button("Attack").disabled).toBe(true);
		click("P1: More");
		click("Ghost 2: More");
		click("Ghost 2: More");
		expect(document.body.textContent).toContain("Not attacking: 1");
		click("Attack");
		await vi.waitFor(() => expect(perform).toHaveBeenCalledTimes(1));
		expect(perform).toHaveBeenCalledWith({
			type: "attackFromPile",
			pile: 5,
			parts: [
				[{ type: "player", id: 1 }, 1],
				[{ type: "otherGhost", id: 0 }, 2],
			],
			tap: false,
		});
	});
	it("with none left, no more can be added", () => {
		for (let i = 0; i < 4; i++) click("P1: More");
		expect(button("Ghost 1: More").disabled).toBe(true);
	});
});
