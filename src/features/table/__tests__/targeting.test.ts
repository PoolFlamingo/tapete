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
const card = (id: number) => ({ id: id as CardId, controlador: 1 }) as unknown as CardView;

describe("choosing a target", () => {
	beforeEach(() => {
		perform.mockClear();
		useScreen.getState().setModo(null);
	});

	it("without a mode it does nothing and the card is clicked as usual", () => {
		expect(chooseCard(card(5), t)).toBe(false);
		expect(choosePlayer(1, t)).toBe(false);
		expect(perform).not.toHaveBeenCalled();
	});

	it("an arrow can end on a player (click their table) and finishes the mode", () => {
		useScreen.getState().setModo({ tipo: "flecha", de: 3 as CardId, flecha: "ataque" });
		expect(choosePlayer(1, t)).toBe(true);
		expect(perform).toHaveBeenCalledWith({
			que: "flecha",
			de: { tipo: "carta", id: 3 },
			a: { tipo: "jugador", id: 1 },
			tipo: "ataque",
		});
		expect(useScreen.getState().modo).toBeNull();
	});

	it("attaching only accepts cards: clicking a player changes nothing", () => {
		useScreen.getState().setModo({ tipo: "adjuntar", carta: 3 as CardId });
		expect(choosePlayer(1, t)).toBe(false);
		expect(useScreen.getState().modo).not.toBeNull();
	});

	it("an arrow to a card on another table targets it and finishes the mode", () => {
		useScreen.getState().setModo({ tipo: "flecha", de: 3 as CardId, flecha: "objetivo" });
		expect(chooseCard(card(9), t)).toBe(true);
		expect(perform).toHaveBeenCalledWith({
			que: "flecha",
			de: { tipo: "carta", id: 3 },
			a: { tipo: "carta", id: 9 },
			tipo: "objetivo",
		});
	});

	it("together, each chosen one puts its arrow to the same target (except the target itself)", async () => {
		perform.mockResolvedValue(true);
		useScreen.getState().setModo({
			tipo: "flecha",
			de: 3 as CardId,
			flecha: "ataque",
			con: [4 as CardId, 9 as CardId],
		});
		expect(chooseCard(card(9), t)).toBe(true);
		await vi.waitFor(() => expect(perform).toHaveBeenCalledTimes(2));
		expect(perform.mock.calls.map(([a]) => a.de.id)).toEqual([3, 4]);
		expect(perform).toHaveBeenLastCalledWith({
			que: "flecha",
			de: { tipo: "carta", id: 4 },
			a: { tipo: "carta", id: 9 },
			tipo: "ataque",
		});
	});

	it("together, if the engine rejects an arrow the others are not sent", async () => {
		perform.mockResolvedValue(false);
		useScreen.getState().setModo({
			tipo: "flecha",
			de: 3 as CardId,
			flecha: "ataque",
			con: [4 as CardId],
		});
		expect(choosePlayer(1, t)).toBe(true);
		await new Promise((r) => setTimeout(r, 0));
		expect(perform).toHaveBeenCalledTimes(1);
	});
});
