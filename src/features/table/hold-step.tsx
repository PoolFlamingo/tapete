import { type MouseEvent, type PointerEvent, type ReactNode, useEffect, useRef } from "react";
import { cn } from "@/lib/utils";
import { createHoldRepeater, type HoldRepeater, LONG_STEP, TAP_STEP } from "./mobile/life-logic";

/**
 * **A − or + that adds ten when held** (life, commander damage, poison…), with the mouse or a
 * finger: a tap adds 1; held for `HOLD_MS` it adds 10 and keeps adding 10 while it stays
 * pressed. Everything goes through the pointer events (the pointer is captured, so leaving the
 * button does not lose the release); the click that arrives after them only counts if it came
 * from the keyboard (`detail === 0`), so Enter and Space still add 1.
 *
 * `onStep` receives the signed amount (±1 or ±10); the latest one is always used, so it may
 * read the current value. With `disabled`, nothing is added.
 *
 * Inside a context menu (the player's life): the pointer down does not reach it, so Radix's own
 * long press does not open the menu while adding ten at a time; and a finger's long press does
 * not open it either (`contextmenu`), while the mouse's right click still does.
 */
export function useHoldStep(sign: 1 | -1, onStep: (delta: number) => void, disabled = false) {
	const last = useRef(onStep);
	last.current = onStep;
	const off = useRef(disabled);
	off.current = disabled;
	const pointer = useRef("mouse");
	const holder = useRef<HoldRepeater | null>(null);
	if (holder.current === null) {
		holder.current = createHoldRepeater(() => {
			if (!off.current) last.current(sign * LONG_STEP);
		});
	}
	useEffect(() => () => holder.current?.cancel(), []);
	return {
		onPointerDown: (e: PointerEvent<HTMLElement>) => {
			pointer.current = e.pointerType;
			if (off.current || e.button !== 0) return;
			e.stopPropagation();
			e.currentTarget.setPointerCapture(e.pointerId);
			holder.current?.download();
		},
		onPointerUp: () => {
			if (holder.current?.upload() && !off.current) last.current(sign * TAP_STEP);
		},
		onPointerCancel: () => holder.current?.cancel(),
		onClick: (e: MouseEvent<HTMLElement>) => {
			if (e.detail === 0 && !off.current) last.current(sign * TAP_STEP);
		},
		// touch: holding the finger adds ten at a time; it must open neither the system menu nor
		// the player's (the mouse's right click still opens it).
		onContextMenu: (e: MouseEvent<HTMLElement>) => {
			if (pointer.current !== "mouse") e.preventDefault();
		},
	};
}

/** A − or + button with `useHoldStep`: a tap adds 1, held adds 10 at a time. */
export function HoldStepButton({
	sign,
	onStep,
	disabled,
	label,
	className,
	children,
}: {
	sign: 1 | -1;
	onStep: (delta: number) => void;
	disabled?: boolean;
	label?: string;
	className?: string;
	children: ReactNode;
}) {
	const handlers = useHoldStep(sign, onStep, disabled);
	return (
		<button
			type="button"
			aria-label={label}
			disabled={disabled}
			className={cn("touch-none select-none", className)}
			{...handlers}
		>
			{children}
		</button>
	);
}
