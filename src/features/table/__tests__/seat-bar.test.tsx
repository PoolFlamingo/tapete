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
	markForTranslation: <T extends string>(s: T) => s,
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
	name: name,
	color: "#fff",
	life: 40,
	eliminated: null,
	team: null,
});

describe("the mobile seat bar", () => {
	let root: Root;
	let stage: HTMLDivElement;

	const paint = () => act(() => root.render(<SeatBar />));
	const buttons = () => [...stage.querySelectorAll("button")];
	const row = (name: string) => {
		const b = buttons().find((x) => x.textContent?.includes(name));
		if (!b) throw new Error(`${name} is missing`);
		return b;
	};
	const press = (b: Element) =>
		act(() => {
			b.dispatchEvent(new MouseEvent("click", { bubbles: true }));
		});

	beforeEach(() => {
		// Without animations, folding removes the bar at once (the animated exit has its own test).
		useUi.getState().setTableSettings({ reduceMotion: true });
		perform.mockClear();
		viewPlayer.mockClear();
		useScreen.getState().setMode(null);
		useTable.setState({
			seats: [1, 2],
			me: 1,
			watching: null,
			cards: {},
			players: { 1: player(1, "Ana"), 2: player(2, "Bea") },
			general: { arrows: [], turn: { active: 1 } },
		} as never);
		stage = document.createElement("div");
		document.body.append(stage);
		root = createRoot(stage);
	});

	afterEach(() => {
		act(() => root.unmount());
		stage.remove();
	});

	it("with no arrow in progress, tapping a player shows their board", () => {
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
	});

	it("with an arrow in progress, tapping a player marks them as the target", () => {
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

	it("the eye shows their board without finishing the arrow, to aim at one of their cards", () => {
		useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" });
		paint();
		const eye = stage.querySelector(`[aria-label="See Bea's board"]`);
		if (!eye) throw new Error("the eye is missing");
		press(eye);
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(perform).not.toHaveBeenCalled();
		expect(useScreen.getState().mode).not.toBeNull();
		// The board already being shown does not need it.
		expect(stage.querySelector(`[aria-label="See Ana's board"]`)).toBeNull();
	});

	it("attaching only accepts cards: tapping still switches boards", () => {
		useScreen.getState().setMode({ kind: "attach", card: 3 as CardId });
		paint();
		press(row("Bea"));
		expect(viewPlayer).toHaveBeenCalledWith(2);
		expect(useScreen.getState().mode).not.toBeNull();
	});

	it("when folded, the bar leaves with an animation and afterwards only the button remains", () => {
		vi.useFakeTimers();
		try {
			useUi.getState().setTableSettings({ reduceMotion: false });
			paint();
			const collapse = stage.querySelector('[aria-label="Fold the player bar"]');
			if (!collapse) throw new Error("the fold button is missing");
			press(collapse);
			// While it leaves both are there: the bar shrinking and the button growing.
			expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(true);
			expect(stage.querySelector('[aria-label="Show the players"]')).not.toBeNull();
			act(() => vi.advanceTimersByTime(200));
			expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(false);
			press(stage.querySelector('[aria-label="Show the players"]') as Element);
			act(() => vi.advanceTimersByTime(200));
			expect(stage.querySelector('[aria-label="Show the players"]')).toBeNull();
		} finally {
			vi.useRealTimers();
		}
	});

	it("folded, it opens by itself when an arrow starts", () => {
		paint();
		const collapse = stage.querySelector('[aria-label="Fold the player bar"]');
		if (!collapse) throw new Error("the fold button is missing");
		press(collapse);
		expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(false);
		act(() =>
			useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" }),
		);
		expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(true);
		// When it ends it goes back to how it was.
		act(() => useScreen.getState().setMode(null));
		expect(buttons().some((b) => b.textContent?.includes("Bea"))).toBe(false);
		press(stage.querySelector('[aria-label="Show the players"]') as Element);
	});

	it("says how much of the board it covers, and nothing when folded or gone", () => {
		const width = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(112);
		const covered = () => useScreen.getState().seatBarWidth;
		paint();
		expect(covered()).toBe(112);
		// A target opens a wider bar by itself: the cards being aimed at stay put.
		width.mockReturnValue(164);
		act(() =>
			useScreen.getState().setMode({ kind: "arrow", source: 3 as CardId, arrow: "attack" }),
		);
		expect(covered()).toBe(112);
		act(() => useScreen.getState().setMode(null));
		width.mockReturnValue(112);
		press(stage.querySelector('[aria-label="Fold the player bar"]') as Element);
		expect(covered()).toBe(0);
		press(stage.querySelector('[aria-label="Show the players"]') as Element);
		expect(covered()).toBe(112);
		act(() => root.render(null));
		expect(covered()).toBe(0);
		width.mockRestore();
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
				turn: { active: 1 },
			},
		} as never);
		paint();
		expect(stage.querySelector('[aria-label="Attacks on Bea: 1"]')).not.toBeNull();
		expect(stage.querySelector('[aria-label^="Attacks on Ana"]')).toBeNull();
	});
});
