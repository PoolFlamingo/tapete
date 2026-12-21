// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { hookKeyboard } from "@/lib/keyboard";

/** A viewport whose height the test changes, like Android's when the keyboard comes and goes. */
function fakeViewport() {
	const viewport = Object.assign(new EventTarget(), { height: 900, offsetTop: 0 });
	vi.stubGlobal("visualViewport", viewport);
	Object.defineProperty(window, "visualViewport", { value: viewport, configurable: true });
	Object.defineProperty(window, "innerHeight", { value: 900, configurable: true });
	return viewport;
}
const frame = () => new Promise((r) => requestAnimationFrame(() => r(undefined)));

describe("a dropdown touched while typing", () => {
	let unhook = () => {};
	afterEach(() => {
		unhook();
		document.body.innerHTML = "";
		vi.unstubAllGlobals();
	});

	async function typing() {
		const viewport = fakeViewport();
		document.body.innerHTML = "<input />";
		document.querySelector("input")?.focus();
		unhook = hookKeyboard();
		viewport.height = 560;
		viewport.dispatchEvent(new Event("resize"));
		await frame();
		await frame();
		expect(document.documentElement.dataset.keyboard).toBe("");
	}
	/** A dropdown that closes on any resize, like Radix's, and opens when touched. */
	function openSelect() {
		const trigger = document.createElement("button");
		trigger.dataset.slot = "select-trigger";
		trigger.dataset.state = "open";
		const clicked = vi.fn(() => {
			trigger.dataset.state = "open";
		});
		trigger.addEventListener("click", clicked);
		document.body.append(trigger);
		const close = () => {
			trigger.dataset.state = "closed";
		};
		window.addEventListener("resize", close, { once: true });
		return { trigger, clicked };
	}

	it("opens again once the keyboard has gone", async () => {
		await typing();
		const { trigger, clicked } = openSelect();
		window.dispatchEvent(new Event("resize"));
		expect(trigger.dataset.state).toBe("closed");
		await vi.waitFor(() => expect(clicked).toHaveBeenCalledTimes(1));
		expect(trigger.dataset.state).toBe("open");
	});

	it("without a keyboard, a resize closes it for good", async () => {
		fakeViewport();
		unhook = hookKeyboard();
		const { clicked } = openSelect();
		window.dispatchEvent(new Event("resize"));
		await new Promise((r) => setTimeout(r, 350));
		expect(clicked).not.toHaveBeenCalled();
	});
});
