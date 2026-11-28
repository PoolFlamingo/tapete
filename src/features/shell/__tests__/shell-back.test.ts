import { describe, expect, it, vi } from "vitest";
import { backDestination, createDoubleTapExit } from "../shell-back";

describe("crearSalidaConDobleToque", () => {
	const mount = (windowMs?: number) => {
		let clock = 1000;
		const notify = vi.fn();
		const exit = vi.fn();
		const goBack = createDoubleTapExit({
			ahora: () => clock,
			avisar: notify,
			salir: exit,
			ventana: windowMs,
		});
		return { atras: goBack, avisar: notify, salir: exit, pasar: (ms: number) => (clock += ms) };
	};

	it("la primera pulsación avisa y no sale", () => {
		const { atras: goBack, avisar: notify, salir: exit } = mount();
		goBack();
		expect(notify).toHaveBeenCalledTimes(1);
		expect(exit).not.toHaveBeenCalled();
	});

	it("la segunda dentro de la ventana sale", () => {
		const { atras: goBack, avisar: notify, salir: exit, pasar: advance } = mount();
		goBack();
		advance(1500);
		goBack();
		expect(exit).toHaveBeenCalledTimes(1);
		expect(notify).toHaveBeenCalledTimes(1);
	});

	it("pasada la ventana vuelve a avisar en vez de salir", () => {
		const { atras: goBack, avisar: notify, salir: exit, pasar: advance } = mount(2000);
		goBack();
		advance(2500);
		goBack();
		expect(exit).not.toHaveBeenCalled();
		expect(notify).toHaveBeenCalledTimes(2);
	});

	it("tras salir, la cuenta empieza de cero", () => {
		const { atras: goBack, avisar: notify, salir: exit, pasar: advance } = mount();
		goBack();
		advance(100);
		goBack();
		advance(100);
		goBack();
		expect(exit).toHaveBeenCalledTimes(1);
		expect(notify).toHaveBeenCalledTimes(2);
	});
});

describe("destinoDeAtras", () => {
	it("solo Diseñar vuelve a Deck", () => {
		expect(backDestination("disenar")).toBe("deck");
		expect(backDestination("deck")).toBeNull();
		expect(backDestination("biblioteca")).toBeNull();
		expect(backDestination("mesa")).toBeNull();
	});
});
