import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";

const perform = vi.fn();
vi.mock("../actions", () => ({ perform: (a: unknown) => perform(a) }));
const setStep = vi.fn();
vi.mock("../operations", () => ({ attach: vi.fn(), setStep: (x: unknown) => setStep(x) }));
vi.mock("sonner", () => ({ toast: { warning: vi.fn() } }));

const { chooseCard, choosePlayer, splitAttack } = await import("../targeting");
const { useScreen } = await import("../screen");
const { useTable } = await import("@/stores/table-store");

const t = (s: string) => s;
const card = (id: number) => ({ id: id as CardId, controller: 1 }) as unknown as CardView;

describe("choosing a target", () => {
	beforeEach(() => {
		perform.mockClear();
		useScreen.getState().setMode(null);
	});

	it("without a mode it does nothing and the card is clicked as usual", () => {
		expect(chooseCard(card(5), t)).toBe(false);
		expect(choosePlayer(1, t)).toBe(false);
		expect(perform).not.toHaveBeenCalled();
	});

	it("an arrow can end on a player (click their table) and finishes the mode", () => {
		useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" });
		expect(choosePlayer(1, t)).toBe(true);
		expect(perform).toHaveBeenCalledWith({
			type: "arrow",
			from: { type: "card", id: 3 },
			to: { type: "player", id: 1 },
			kind: "attack",
		});
		expect(useScreen.getState().mode).toBeNull();
	});

	it("attaching only accepts cards: clicking a player changes nothing", () => {
		useScreen.getState().setMode({ kind: "attach", card: 3 as CardId });
		expect(choosePlayer(1, t)).toBe(false);
		expect(useScreen.getState().mode).not.toBeNull();
	});

	it("an arrow to a card on another table targets it and finishes the mode", () => {
		useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "target" });
		expect(chooseCard(card(9), t)).toBe(true);
		expect(perform).toHaveBeenCalledWith({
			type: "arrow",
			from: { type: "card", id: 3 },
			to: { type: "card", id: 9 },
			kind: "target",
		});
	});

	it("together, each chosen one puts its arrow to the same target (except the target itself)", async () => {
		perform.mockResolvedValue(true);
		useScreen.getState().setMode({
			kind: "arrow",
			source: 3 as CardId,
			arrow: "attack",
			others: [4 as CardId, 9 as CardId],
		});
		expect(chooseCard(card(9), t)).toBe(true);
		await vi.waitFor(() => expect(perform).toHaveBeenCalledTimes(2));
		expect(perform.mock.calls.map(([a]) => a.from.id)).toEqual([3, 4]);
		expect(perform).toHaveBeenLastCalledWith({
			type: "arrow",
			from: { type: "card", id: 4 },
			to: { type: "card", id: 9 },
			kind: "attack",
		});
	});

	it("together, if the engine rejects an arrow the others are not sent", async () => {
		perform.mockResolvedValue(false);
		useScreen.getState().setMode({
			kind: "arrow",
			source: 3 as CardId,
			arrow: "attack",
			others: [4 as CardId],
		});
		expect(choosePlayer(1, t)).toBe(true);
		await new Promise((r) => setTimeout(r, 0));
		expect(perform).toHaveBeenCalledTimes(1);
	});
});

describe("the combat assistance", () => {
	const creature = (
		id: number,
		o: Partial<{ controller: number; tapped: boolean; keywords: string[] }> = {},
	) =>
		({
			id: id as CardId,
			controller: o.controller ?? 0,
			zone: { type: "owned", player: o.controller ?? 0, zone: "battlefield" },
			counters: {},
			keywords: o.keywords ?? [],
			tapped: o.tapped ?? false,
			faceDown: false,
			face: 0,
			attachedTo: null,
			pt: { fixed: null, others: [0, 0], untilEndOfTurn: [0, 0] },
			origin: { info: { power: "2", toughness: "2" } },
		}) as unknown as CardView;
	const table = (combat: boolean) =>
		useTable.setState({
			me: 0,
			variants: { combat } as never,
			cards: {
				1: creature(1),
				2: creature(2, { keywords: ["Vigilance"] }),
				7: creature(7, { controller: 1 }),
			},
		});

	beforeEach(() => {
		perform.mockClear();
		perform.mockResolvedValue(true);
		useScreen.getState().setMode(null);
	});

	it("attacking taps who has no vigilance, only with the assistance", async () => {
		table(true);
		useScreen
			.getState()
			.setMode({ kind: "arrow", source: 1 as CardId, arrow: "attack", others: [2 as CardId] });
		choosePlayer(1, t);
		await vi.waitFor(() => expect(perform).toHaveBeenCalledTimes(3));
		expect(perform).toHaveBeenLastCalledWith({ type: "tap", cards: [1], tapped: true });
		perform.mockClear();
		table(false);
		useScreen.getState().setMode({ kind: "arrow", source: 1 as CardId, arrow: "attack" });
		choosePlayer(1, t);
		await vi.waitFor(() => expect(perform).toHaveBeenCalledTimes(1));
		expect(perform.mock.calls[0][0].type).toBe("arrow");
	});

	it("an attack arrow to a creature (a block, as before) taps nothing", async () => {
		table(true);
		useScreen.getState().setMode({ kind: "arrow", source: 1 as CardId, arrow: "attack" });
		chooseCard(useTable.getState().cards[7] as CardView, t);
		await vi.waitFor(() => expect(perform).toHaveBeenCalledTimes(1));
		await new Promise((r) => setTimeout(r, 0));
		expect(perform.mock.calls.map(([a]) => a.type)).toEqual(["arrow"]);
	});

	it("choosing blockers goes on until «Done»: each creature of mine blocks the attacker", () => {
		table(true);
		useScreen.getState().setMode({ kind: "block", attacker: 7 as CardId });
		expect(chooseCard(useTable.getState().cards[1] as CardView, t)).toBe(true);
		expect(chooseCard(useTable.getState().cards[2] as CardView, t)).toBe(true);
		expect(perform.mock.calls.map(([a]) => [a.from.id, a.to.id, a.kind])).toEqual([
			[1, 7, "block"],
			[2, 7, "block"],
		]);
		expect(useScreen.getState().mode).toEqual({ kind: "block", attacker: 7 });
		// Someone else's creature does not block for me.
		perform.mockClear();
		chooseCard(useTable.getState().cards[7] as CardView, t);
		expect(perform).not.toHaveBeenCalled();
	});

	it("blocking, a player's seat only changes the board: the mode stays", () => {
		table(true);
		useScreen.getState().setMode({ kind: "arrow", source: 1 as CardId, arrow: "block" });
		expect(choosePlayer(1, t)).toBe(false);
		expect(perform).not.toHaveBeenCalled();
		expect(useScreen.getState().mode).not.toBeNull();
		// «Attack / target» from a creature whose controller is being attacked by that player, too.
		useTable.setState({
			general: {
				arrows: [
					{
						from: { type: "card", id: 7 },
						to: { type: "player", id: 0 },
						kind: "attack",
						ofPlayer: 1,
					},
				],
			} as never,
		});
		useScreen.getState().setMode({ kind: "arrow", source: 1 as CardId, arrow: "attack" });
		expect(choosePlayer(1, t)).toBe(false);
		expect(perform).not.toHaveBeenCalled();
		useTable.setState({ general: null });
	});
});

describe("attacking with a pile", () => {
	const creature = (id: number, o: object = {}) =>
		({
			id,
			controller: 0,
			amount: 1,
			groupedUnder: null,
			attachedTo: null,
			counters: {},
			keywords: [],
			tapped: false,
			face: 0,
			zone: { type: "owned", player: 0, zone: "battlefield" },
			pt: { fixed: null, others: [0, 0], untilEndOfTurn: [0, 0] },
			origin: { name: `C${id}`, info: { power: "2", toughness: "2", kind: "Creature" } },
			...o,
		}) as unknown as CardView;
	const set = (cards: CardView[], combat = false) =>
		useTable.setState({
			me: 0,
			cards: Object.fromEntries(cards.map((c) => [c.id, c])),
			variants: { combat } as never,
		});

	beforeEach(() => {
		perform.mockReset();
		perform.mockResolvedValue(true);
		useScreen.getState().setMode(null);
	});

	it("a pile of cards attacks whole, each one with its arrow", async () => {
		set([creature(3), creature(4, { groupedUnder: 3 }), creature(5, { groupedUnder: 3 })]);
		useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" });
		choosePlayer(1, t);
		await vi.waitFor(() => expect(perform).toHaveBeenCalledTimes(3));
		expect(perform.mock.calls.map(([a]) => a.from.id)).toEqual([3, 4, 5]);
	});

	it("pointing at a creature is only the one on top", async () => {
		set([creature(3), creature(4, { groupedUnder: 3 }), creature(9, { controller: 1 })]);
		useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" });
		chooseCard(creature(9, { controller: 1 }), t);
		await new Promise((r) => setTimeout(r, 0));
		expect(perform).toHaveBeenCalledTimes(1);
	});

	it("split, it is a single action and it taps only with the combat assistance", async () => {
		const parts: Parameters<typeof splitAttack>[1] = [
			[{ type: "ghost" }, 2],
			[{ type: "otherGhost", id: 0 }, 1],
		];
		set([creature(3, { amount: 4 })]);
		await splitAttack(3 as CardId, parts, t);
		expect(perform).toHaveBeenLastCalledWith({
			type: "attackFromPile",
			pile: 3,
			parts,
			tap: false,
		});
		set([creature(3, { amount: 4 })], true);
		await splitAttack(3 as CardId, parts, t);
		expect(perform).toHaveBeenLastCalledWith(expect.objectContaining({ tap: true }));
		set([creature(3, { amount: 4, keywords: ["Vigilance"] })], true);
		await splitAttack(3 as CardId, parts, t);
		expect(perform).toHaveBeenLastCalledWith(expect.objectContaining({ tap: false }));
		expect(perform).toHaveBeenCalledTimes(3);
	});
});
