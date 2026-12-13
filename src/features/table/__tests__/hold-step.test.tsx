// @vitest-environment happy-dom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HoldStepButton } from "../hold-step";
import { HOLD_MS, REPEAT_MS } from "../mobile/life-logic";

let root: Root;
let host: HTMLDivElement;
const onStep = vi.fn();
const outer = vi.fn();

function render(disabled = false) {
	act(() =>
		root.render(
			<div onPointerDown={outer}>
				<HoldStepButton sign={-1} onStep={onStep} disabled={disabled}>
					−
				</HoldStepButton>
			</div>,
		),
	);
	return host.querySelector("button") as HTMLButtonElement;
}

function pointer(b: HTMLElement, type: "pointerdown" | "pointerup", pointerType = "mouse") {
	act(() => {
		b.dispatchEvent(
			new PointerEvent(type, { bubbles: true, button: 0, pointerId: 1, pointerType }),
		);
	});
}

beforeEach(() => {
	vi.useFakeTimers();
	onStep.mockClear();
	outer.mockClear();
	host = document.createElement("div");
	document.body.append(host);
	root = createRoot(host);
	// happy-dom has no pointer capture.
	HTMLElement.prototype.setPointerCapture = () => {};
});

afterEach(() => {
	act(() => root.unmount());
	host.remove();
	vi.useRealTimers();
});

describe("HoldStepButton", () => {
	it("a tap moves one", () => {
		const b = render();
		pointer(b, "pointerdown");
		pointer(b, "pointerup");
		expect(onStep.mock.calls).toEqual([[-1]]);
	});

	it("held, it moves ten and keeps repeating; releasing adds no extra one", () => {
		const b = render();
		pointer(b, "pointerdown", "touch");
		act(() => vi.advanceTimersByTime(HOLD_MS + REPEAT_MS * 2));
		pointer(b, "pointerup", "touch");
		expect(onStep.mock.calls).toEqual([[-10], [-10], [-10]]);
	});

	it("the press does not reach the player's menu around it", () => {
		const b = render();
		pointer(b, "pointerdown", "touch");
		pointer(b, "pointerup", "touch");
		expect(outer).not.toHaveBeenCalled();
	});

	it("the keyboard's click moves one; the mouse's click after the pointer does not repeat it", () => {
		const b = render();
		act(() => b.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 0 })));
		act(() => b.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 1 })));
		expect(onStep.mock.calls).toEqual([[-1]]);
	});

	it("disabled, nothing moves", () => {
		const b = render(true);
		pointer(b, "pointerdown");
		act(() => vi.advanceTimersByTime(HOLD_MS * 3));
		pointer(b, "pointerup");
		expect(onStep).not.toHaveBeenCalled();
	});
});
