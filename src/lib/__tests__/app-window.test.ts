import { beforeEach, describe, expect, it, vi } from "vitest";

// The fake window: it stores whether it is full screen and records each command.
const state = { completa: false, ordenes: [] as boolean[], falla: false };
vi.mock("@tauri-apps/api/window", () => ({
	getCurrentWindow: () => ({
		isFullscreen: async () => state.completa,
		setFullscreen: async (enabled: boolean) => {
			if (state.falla) throw new Error("sin permiso");
			// It takes a moment, like the system: whatever arrives meanwhile has to wait.
			await new Promise((r) => setTimeout(r, 5));
			state.ordenes.push(enabled);
			state.completa = enabled;
		},
	}),
}));

const { toggleFullscreen, isFullscreenKey, useAppWindow } = await import("../app-window");

const onKey = (key: string, extra: Partial<KeyboardEvent> = {}) => ({
	key,
	ctrlKey: false,
	altKey: false,
	metaKey: false,
	shiftKey: false,
	...extra,
});

describe("isFullscreenKey", () => {
	it("is F11 alone", () => {
		expect(isFullscreenKey(onKey("F11"))).toBe(true);
	});
	it("with Ctrl, Alt, Meta or Shift it is something else", () => {
		expect(isFullscreenKey(onKey("F11", { ctrlKey: true }))).toBe(false);
		expect(isFullscreenKey(onKey("F11", { altKey: true }))).toBe(false);
		expect(isFullscreenKey(onKey("F11", { metaKey: true }))).toBe(false);
		expect(isFullscreenKey(onKey("F11", { shiftKey: true }))).toBe(false);
	});
	it("other keys are not", () => {
		expect(isFullscreenKey(onKey("F10"))).toBe(false);
		expect(isFullscreenKey(onKey("f"))).toBe(false);
	});
});

describe("toggleFullscreen", () => {
	beforeEach(() => {
		state.completa = false;
		state.ordenes = [];
		state.falla = false;
		useAppWindow.setState({ completa: false });
	});

	it("enters and records the state the window reports", async () => {
		await toggleFullscreen();
		expect(state.ordenes).toEqual([true]);
		expect(useAppWindow.getState().completa).toBe(true);
	});

	it("leaves again", async () => {
		await toggleFullscreen();
		await toggleFullscreen();
		expect(state.ordenes).toEqual([true, false]);
		expect(useAppWindow.getState().completa).toBe(false);
	});

	it("two presses in a row are handled one after the other, not at once", async () => {
		const a = toggleFullscreen();
		const b = toggleFullscreen();
		await Promise.all([a, b]);
		// Without the queue, both would read «no» and ask to enter twice.
		expect(state.ordenes).toEqual([true, false]);
		expect(useAppWindow.getState().completa).toBe(false);
	});

	it("if the window refuses, nothing breaks and the state stays the real one", async () => {
		state.falla = true;
		await expect(toggleFullscreen()).resolves.toBeUndefined();
		expect(useAppWindow.getState().completa).toBe(false);
		// And the queue is not left broken for the next one.
		state.falla = false;
		await toggleFullscreen();
		expect(useAppWindow.getState().completa).toBe(true);
	});
});
