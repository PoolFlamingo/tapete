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

describe("elegir objetivo", () => {
	beforeEach(() => {
		perform.mockClear();
		useScreen.getState().setModo(null);
	});

	it("sin modo no hace nada y la carta se pulsa como siempre", () => {
		expect(chooseCard(card(5), t)).toBe(false);
		expect(choosePlayer(1, t)).toBe(false);
		expect(perform).not.toHaveBeenCalled();
	});

	it("una flecha puede acabar en un jugador (pulsar su mesa) y termina el modo", () => {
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

	it("adjuntar solo admite cartas: pulsar un jugador no cambia nada", () => {
		useScreen.getState().setModo({ tipo: "adjuntar", carta: 3 as CardId });
		expect(choosePlayer(1, t)).toBe(false);
		expect(useScreen.getState().modo).not.toBeNull();
	});

	it("una flecha a una carta de otra mesa la apunta y termina el modo", () => {
		useScreen.getState().setModo({ tipo: "flecha", de: 3 as CardId, flecha: "objetivo" });
		expect(chooseCard(card(9), t)).toBe(true);
		expect(perform).toHaveBeenCalledWith({
			que: "flecha",
			de: { tipo: "carta", id: 3 },
			a: { tipo: "carta", id: 9 },
			tipo: "objetivo",
		});
	});

	it("en conjunto, cada elegida pone su flecha al mismo objetivo (menos el propio objetivo)", async () => {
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

	it("en conjunto, si el motor rechaza una flecha no se mandan las demás", async () => {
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
