import { describe, expect, it, vi } from "vitest";
import { backDestination, createDoubleTapExit } from "../shell-back";

describe("createDoubleTapExit", () => {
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

	it("the first press warns and does not exit", () => {
		const { atras: goBack, avisar: notify, salir: exit } = mount();
		goBack();
		expect(notify).toHaveBeenCalledTimes(1);
		expect(exit).not.toHaveBeenCalled();
	});

	it("the second one within the window exits", () => {
		const { atras: goBack, avisar: notify, salir: exit, pasar: advance } = mount();
		goBack();
		advance(1500);
		goBack();
		expect(exit).toHaveBeenCalledTimes(1);
		expect(notify).toHaveBeenCalledTimes(1);
	});

	it("past the window it warns again instead of exiting", () => {
		const { atras: goBack, avisar: notify, salir: exit, pasar: advance } = mount(2000);
		goBack();
		advance(2500);
		goBack();
		expect(exit).not.toHaveBeenCalled();
		expect(notify).toHaveBeenCalledTimes(2);
	});

	it("after exiting, the count starts from zero", () => {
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

describe("backDestination", () => {
	it("only Design goes back to Deck", () => {
		expect(backDestination("disenar")).toBe("deck");
		expect(backDestination("deck")).toBeNull();
		expect(backDestination("biblioteca")).toBeNull();
		expect(backDestination("mesa")).toBeNull();
	});
});
