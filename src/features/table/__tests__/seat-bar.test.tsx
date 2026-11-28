// @vitest-environment happy-dom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CardId } from "@/bindings/CardId";

const perform = vi.fn();
const viewPlayer = vi.fn();
vi.mock("../actions", () => ({ perform: (a: unknown) => perform(a) }));
vi.mock("../operations", () => ({ attach: vi.fn() }));
vi.mock("../viewing", () => ({
	viewPlayer: (id: number) => viewPlayer(id),
	useFollowSetting: () => [true, () => {}],
}));
vi.mock("sonner", () => ({ toast: { warning: vi.fn() } }));
vi.mock("@/components/icon", () => ({ Icon: () => null }));
vi.mock("@/components/ui/scroll-area", () => ({
	ScrollArea: ({ children }: { children: React.ReactNode }) => <div>{children}</div>,
}));
vi.mock("@/components/language-provider", () => ({
	useLang: () => ({
		t: (s: string, p?: Record<string, unknown>) =>
			Object.entries(p ?? {}).reduce((r, [k, v]) => r.replace(`{${k}}`, String(v)), s),
	}),
}));

const { useTable } = await import("@/stores/table-store");
const { useScreen } = await import("../screen");
const { useUi } = await import("@/stores/ui-store");
const { SeatBar } = await import("../mobile/seat-bar");

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const player = (id: number, name: string) => ({
	id,
	nombre: name,
	color: "#fff",
	vida: 40,
	eliminado: null,
	equipo: null,
});

describe("la barra de asientos del móvil", () => {
	let root: Root;
	let stage: HTMLDivElement;

	const paint = () => act(() => root.render(<SeatBar />));
	const buttons = () => [...stage.querySelectorAll("button")];
	const row = (name: string) => {
		const b = buttons().find((x) => x.textContent?.includes(name));
		if (!b) throw new Error(`no está ${name}`);
		return b;
	};
	const press = (b: Element) =>
		act(() => {
			b.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

	beforeEach(() => {
		// Sin animaciones, plegar quita la barra al momento (la salida animada tiene su test).
		useUi.getState().setMesa({ reducirAnimaciones: true });
		perform.mockClear();
		viewPlayer.mockClear();
		useScreen.getState().setModo(null);
		useTable.setState({
			asientos: [1, 2],
			yo: 1,
			mirando: null,
			cartas: {},
			jugadores: { 1: player(1, "Ana"), 2: player(2, "Bea") },
			general: { flechas: [], turno: { activo: 1 } },
		} as never);
		stage = document.createElement("div");
		document.body.append(stage);
		root = createRoot(stage);
	});

	afterEach(() => {
		act(() => root.unmount());
		stage.remove();
	});

	it("sin flecha en marcha, tocar a un jugador enseña su tablero", () => {
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
	});

	it("con una flecha en marcha, tocar a un jugador lo marca como objetivo", () => {
		useScreen.getState().setModo({ tipo: "flecha", de: 3 as CardId, flecha: "ataque" });
		paint();
		press(row("Bea"));
		expect(perform).toHaveBeenCalledWith({
			que: "flecha",
			de: { tipo: "carta", id: 3 },
			a: { tipo: "jugador", id: 2 },
			tipo: "ataque",
		});
		expect(viewPlayer).not.toHaveBeenCalled();
		expect(useScreen.getState().modo).toBeNull();
	});

	it("el ojo enseña su tablero sin terminar la flecha, para apuntar a una de sus cartas", () => {
		useScreen.getState().setModo({ tipo: "flecha", de: 3 as CardId, flecha: "ataque" });
		paint();
		const eye = stage.querySelector('[aria-label="Ver el tablero de Bea"]');
		if (!eye) throw new Error("no está el ojo");
		press(eye);
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
		expect(useScreen.getState().modo).not.toBeNull();
		// El tablero que ya se ve no lo necesita.
		expect(stage.querySelector('[aria-label="Ver el tablero de Ana"]')).toBeNull();
	});

	it("adjuntar solo admite cartas: tocar sigue cambiando de tablero", () => {
		useScreen.getState().setModo({ tipo: "adjuntar", carta: 3 as CardId });
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(useScreen.getState().modo).not.toBeNull();
	});

	it("al plegarla, la barra sale animada y después queda solo el botón", () => {
		vi.useFakeTimers();
		try {
			useUi.getState().setMesa({ reducirAnimaciones: false });
			paint();
			const collapse = stage.querySelector('[aria-label="Plegar la barra de jugadores"]');
			if (!collapse) throw new Error("no está el botón de plegar");
			press(collapse);
			// Mientras sale siguen los dos: la barra encogiéndose y el botón creciendo.
			expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(true);
			expect(stage.querySelector('[aria-label="Enseñar los jugadores"]')).not.toBeNull();
			act(() => vi.advanceTimersByTime(200));
			expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(false);
			press(stage.querySelector('[aria-label="Enseñar los jugadores"]') as Element);
			act(() => vi.advanceTimersByTime(200));
			expect(stage.querySelector('[aria-label="Enseñar los jugadores"]')).toBeNull();
		} finally {
			vi.useRealTimers();
		}
	});

	it("plegada, se abre sola al empezar una flecha", () => {
		paint();
		const collapse = stage.querySelector('[aria-label="Plegar la barra de jugadores"]');
		if (!collapse) throw new Error("no está el botón de plegar");
		press(collapse);
		expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(false);
		act(() => useScreen.getState().setModo({ tipo: "flecha", de: 3 as CardId, flecha: "ataque" }));
		expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(true);
		// Al terminar vuelve a como estaba.
		act(() => useScreen.getState().setModo(null));
		expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(false);
		press(stage.querySelector('[aria-label="Enseñar los jugadores"]') as Element);
	});

	it("enseña cuántos ataques tiene cada jugador", () => {
		useTable.setState({
			general: {
				flechas: [
					{
						de: { tipo: "carta", id: 3 },
						a: { tipo: "jugador", id: 2 },
						tipo: "ataque",
						deJugador: 1,
					},
				],
				turno: { activo: 1 },
			},
		} as never);
		paint();
		expect(stage.querySelector('[aria-label="Ataques contra Bea: 1"]')).not.toBeNull();
		expect(stage.querySelector('[aria-label^="Ataques contra Ana"]')).toBeNull();
	});
});
