// @vitest-environment happy-dom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CardId } from "@/bindings/CardId";

const perform = vi.fn();
const viewPlayer = vi.fn();
vi.mock("../actions", () => ({ perform: (a: unknown) => perform(a) }));
vi.mock("../operations", () => ({ attach: vi.fn() }));
vi.mock("../viewing", () => ({ viewPlayer: (id: number) => viewPlayer(id) }));
vi.mock("../live/emit", () => ({ sendPing: vi.fn() }));
vi.mock("../originals", () => ({ toggleOriginals: vi.fn() }));
vi.mock("../board-layout-selector", () => ({
	useBoardLayout: () => ({ config: { modo: "unico" } }),
}));
vi.mock("../connection", () => ({ leave: vi.fn() }));
vi.mock("../net/net-connection", () => ({ rejoinNet: vi.fn() }));
vi.mock("@/lib/ipc", () => ({ call: vi.fn() }));
vi.mock("sonner", () => ({ toast: { warning: vi.fn() } }));
vi.mock("@/components/icon", () => ({ Icon: () => null }));
vi.mock("@/components/confirm", () => ({ ConfirmDialog: () => null }));
vi.mock("@/components/contextual-content", () => ({ ContextualContent: () => null }));
vi.mock("@/components/tap-help", () => ({
	TapHelp: ({ children }: { children: React.ReactNode }) => children,
}));
vi.mock("@/components/ui/context-menu", () => ({
	ContextMenu: ({ children }: { children: React.ReactNode }) => children,
	ContextMenuTrigger: ({ children }: { children: React.ReactNode }) => children,
	ContextMenuItem: () => null,
}));
vi.mock("@/components/ui/with-tooltip", () => ({
	WithTooltip: ({ children }: { children: React.ReactNode }) => children,
}));
vi.mock("@/components/language-provider", () => ({
	useLang: () => ({
		t: (s: string, p?: Record<string, unknown>) =>
			Object.entries(p ?? {}).reduce((r, [k, v]) => r.replace(`{${k}}`, String(v)), s),
	}),
}));

const { useTable } = await import("@/stores/table-store");
const { useScreen } = await import("../screen");
const { BoardSelector } = await import("../net/net-status");

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const player = (id: number, name: string) => ({
	id,
	nombre: name,
	color: "#fff",
	vida: 40,
	eliminado: null,
	equipo: null,
});

describe("la lista de jugadores de «Un solo tablero»", () => {
	let root: Root;
	let stage: HTMLDivElement;

	const paint = () => act(() => root.render(<BoardSelector />));
	const row = (name: string) => {
		const b = [...stage.querySelectorAll("button")].find((x) => x.textContent?.includes(name));
		if (!b) throw new Error(`no está ${name}`);
		return b;
	};
	const press = (b: Element) =>
		act(() => {
			b.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

	beforeEach(() => {
		perform.mockClear();
		viewPlayer.mockClear();
		useScreen.getState().setModo(null);
		useTable.setState({
			asientos: [1, 2],
			yo: 1,
			mirando: null,
			cartas: {},
			jugadores: { 1: player(1, "Ana"), 2: player(2, "Bea") },
			general: { flechas: [], equipos: [], turno: { activo: 1 } },
		} as never);
		stage = document.createElement("div");
		document.body.append(stage);
		root = createRoot(stage);
	});

	afterEach(() => {
		act(() => root.unmount());
		stage.remove();
	});

	it("sin flecha en marcha, pulsar a un jugador enseña su tablero", () => {
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
	});

	it("con una flecha en marcha, pulsar a un jugador lo marca como objetivo", () => {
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

	it("el ojo enseña su tablero sin terminar la flecha", () => {
		useScreen.getState().setModo({ tipo: "flecha", de: 3 as CardId, flecha: "ataque" });
		paint();
		const eye = stage.querySelector('[aria-label="Ver el tablero de Bea"]');
		if (!eye) throw new Error("no está el ojo");
		press(eye);
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
		expect(useScreen.getState().modo).not.toBeNull();
		expect(stage.querySelector('[aria-label="Ver el tablero de Ana"]')).toBeNull();
	});

	it("adjuntar solo admite cartas: pulsar sigue cambiando de tablero", () => {
		useScreen.getState().setModo({ tipo: "adjuntar", carta: 3 as CardId });
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(useScreen.getState().modo).not.toBeNull();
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
				equipos: [],
				turno: { activo: 1 },
			},
		} as never);
		paint();
		expect(stage.querySelector('[aria-label="Ataques contra Bea: 1"]')).not.toBeNull();
	});
});
