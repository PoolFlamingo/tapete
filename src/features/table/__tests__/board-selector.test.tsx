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
	useBoardLayout: () => ({ config: { mode: "single" } }),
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
	markForTranslation: <T extends string>(s: T) => s,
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
	name: name,
	color: "#fff",
	life: 40,
	eliminated: null,
	team: null,
});

describe("the player list of «One board only»", () => {
	let root: Root;
	let stage: HTMLDivElement;

	const paint = () => act(() => root.render(<BoardSelector />));
	const row = (name: string) => {
		const b = [...stage.querySelectorAll("button")].find((x) => x.textContent?.includes(name));
		if (!b) throw new Error(`${name} is missing`);
		return b;
	};
	const press = (b: Element) =>
		act(() => {
			b.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

	beforeEach(() => {
		perform.mockClear();
		viewPlayer.mockClear();
		useScreen.getState().setMode(null);
		useTable.setState({
			seats: [1, 2],
			me: 1,
			watching: null,
			cards: {},
			players: { 1: player(1, "Ana"), 2: player(2, "Bea") },
			general: { arrows: [], teams: [], turn: { active: 1 } },
		} as never);
		stage = document.createElement("div");
		document.body.append(stage);
		root = createRoot(stage);
	});

	afterEach(() => {
		act(() => root.unmount());
		stage.remove();
	});

	it("with no arrow in progress, clicking a player shows their board", () => {
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
	});

	it("with an arrow in progress, clicking a player marks them as the target", () => {
		useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" });
		paint();
		press(row("Bea"));
		expect(perform).toHaveBeenCalledWith({
			type: "arrow",
			from: { type: "card", id: 3 },
			to: { type: "player", id: 2 },
			kind: "attack",
		});
		expect(viewPlayer).not.toHaveBeenCalled();
		expect(useScreen.getState().mode).toBeNull();
	});

	it("the eye shows their board without finishing the arrow", () => {
		useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" });
		paint();
		const eye = stage.querySelector(`[aria-label="See Bea's board"]`);
		if (!eye) throw new Error("the eye is missing");
		press(eye);
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
		expect(useScreen.getState().mode).not.toBeNull();
		expect(stage.querySelector(`[aria-label="See Ana's board"]`)).toBeNull();
	});

	it("attaching only accepts cards: clicking still switches boards", () => {
		useScreen.getState().setMode({ kind: "attach", card: 3 as CardId });
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(useScreen.getState().mode).not.toBeNull();
	});

	it("shows how many attacks each player has", () => {
		useTable.setState({
			general: {
				arrows: [
					{
						from: { type: "card", id: 3 },
						to: { type: "player", id: 2 },
						kind: "attack",
						ofPlayer: 1,
					},
				],
				teams: [],
				turn: { active: 1 },
			},
		} as never);
		paint();
		expect(stage.querySelector('[aria-label="Attacks on Bea: 1"]')).not.toBeNull();
	});
});
