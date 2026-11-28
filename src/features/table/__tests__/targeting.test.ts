import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";

const perform = vi.fn();
vi.mock("../actions", () => ({ perform: (a: unknown) => perform(a) }));
vi.mock("../operations", () => ({ attach: vi.fn() }));
vi.mock("sonner", () => ({ toast: { warning: vi.fn() } }));

const { chooseCard, choosePlayer } = await import("../targeting");
const { useScreen } = await import("../screen");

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
		useScreen.getState().setMode({ kind: "flecha", source: 3 as CardId, arrow: "attack" });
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
		useScreen.getState().setMode({ kind: "adjuntar", card: 3 as CardId });
		expect(choosePlayer(1, t)).toBe(false);
		expect(useScreen.getState().mode).not.toBeNull();
	});

	it("an arrow to a card on another table targets it and finishes the mode", () => {
		useScreen.getState().setMode({ kind: "flecha", source: 3 as CardId, arrow: "target" });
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
			kind: "flecha",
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
			kind: "flecha",
			source: 3 as CardId,
			arrow: "attack",
			others: [4 as CardId],
		});
		expect(choosePlayer(1, t)).toBe(true);
		await new Promise((r) => setTimeout(r, 0));
		expect(perform).toHaveBeenCalledTimes(1);
	});
});
