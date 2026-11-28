import { beforeEach, describe, expect, it, vi } from "vitest";

// La ventana de mentira: guarda si está a pantalla completa y apunta cada orden.
const state = { completa: false, ordenes: [] as boolean[], falla: false };
vi.mock("@tauri-apps/api/window", () => ({
	getCurrentWindow: () => ({
		isFullscreen: async () => state.completa,
		setFullscreen: async (enabled: boolean) => {
			if (state.falla) throw new Error("sin permiso");
			// Tarda un poco, como el sistema: lo que llegue en medio tiene que esperar.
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

describe("esTeclaPantallaCompleta", () => {
	it("es F11 solo", () => {
		expect(isFullscreenKey(onKey("F11"))).toBe(true);
	});
	it("con Ctrl, Alt, Meta o Mayús es de otra cosa", () => {
		expect(isFullscreenKey(onKey("F11", { ctrlKey: true }))).toBe(false);
		expect(isFullscreenKey(onKey("F11", { altKey: true }))).toBe(false);
		expect(isFullscreenKey(onKey("F11", { metaKey: true }))).toBe(false);
		expect(isFullscreenKey(onKey("F11", { shiftKey: true }))).toBe(false);
	});
	it("otras teclas no", () => {
		expect(isFullscreenKey(onKey("F10"))).toBe(false);
		expect(isFullscreenKey(onKey("f"))).toBe(false);
	});
});

describe("alternarPantallaCompleta", () => {
	beforeEach(() => {
		state.completa = false;
		state.ordenes = [];
		state.falla = false;
		useAppWindow.setState({ completa: false });
	});

	it("entra y apunta el estado que la ventana dice", async () => {
		await toggleFullscreen();
		expect(state.ordenes).toEqual([true]);
		expect(useAppWindow.getState().completa).toBe(true);
	});

	it("vuelve a salir", async () => {
		await toggleFullscreen();
		await toggleFullscreen();
		expect(state.ordenes).toEqual([true, false]);
		expect(useAppWindow.getState().completa).toBe(false);
	});

	it("dos pulsaciones seguidas se atienden una tras otra, no a la vez", async () => {
		const a = toggleFullscreen();
		const b = toggleFullscreen();
		await Promise.all([a, b]);
		// Sin la cola, las dos leerían «no» y pedirían entrar las dos veces.
		expect(state.ordenes).toEqual([true, false]);
		expect(useAppWindow.getState().completa).toBe(false);
	});

	it("si la ventana no deja, no revienta y el estado sigue siendo el real", async () => {
		state.falla = true;
		await expect(toggleFullscreen()).resolves.toBeUndefined();
		expect(useAppWindow.getState().completa).toBe(false);
		// Y la cola no se queda rota para la siguiente.
		state.falla = false;
		await toggleFullscreen();
		expect(useAppWindow.getState().completa).toBe(true);
	});
});
