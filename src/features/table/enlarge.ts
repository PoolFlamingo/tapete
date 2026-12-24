import { type PointerEvent, useEffect, useMemo } from "react";
import type { CardId } from "@/bindings/CardId";
import { useTable } from "@/stores/table-store";

/**
 * **Reading a card enlarged** (the large view, `large-view.tsx`). With the mouse
 * or pen it is entering and leaving the card; with a finger there is no "hover",
 * so it is a tap: the tapped card stays enlarged until another is tapped, you tap
 * outside or press its close button. The 11 places on the table that show it go
 * through here, so tapping and pointing behave the same in all of them.
 */

export type EnlargeEvent = "enter" | "leave" | "tap";

/** The pointers with which you can "hover" a card. */
export function hasHover(pointerKind: string): boolean {
	return pointerKind === "mouse" || pointerKind === "pen";
}

/**
 * The enlarged card after an event on `id`: `undefined` if nothing changes.
 * Leaving only removes it if it is the one shown (not if you already moved to
 * another).
 */
export function hoverAfter<T extends number | string>(
	current: T | null,
	id: T,
	enlargeEvent: EnlargeEvent,
	pointerKind: string,
): T | null | undefined {
	if (hasHover(pointerKind)) {
		if (enlargeEvent === "enter") return id;
		if (enlargeEvent === "leave") return current === id ? null : undefined;
		return undefined;
	}
	// With a finger, entering and leaving are finger down and up: only the tap counts.
	return enlargeEvent === "tap" ? id : undefined;
}

function apply(id: CardId, enlargeEvent: EnlargeEvent, kind: string) {
	const m = useTable.getState();
	const next = hoverAfter(m.over, id, enlargeEvent, kind);
	if (next !== undefined && next !== m.over) m.setOver(next);
}

export type EnlargeHandlers = {
	// touch: a tap (`onPointerUp`); entering and leaving are for the mouse.
	onPointerEnter: (e: PointerEvent) => void;
	onPointerLeave: (e: PointerEvent) => void;
	onPointerUp: (e: PointerEvent) => void;
	/** Mark so that tapping outside what is being read does not close it when tapping it. */
	"data-enlargeable": "";
};

const IGNORE_TOUCH = (): void => {};

/**
 * The handlers to read `id` enlarged. `withTouch: false` for what already has
 * its own tap gesture (the board cards: tapping, holding and dragging are three
 * different things, `board.tsx`).
 */
export function enlargeHandlers(id: CardId, withTouch = true): EnlargeHandlers {
	return {
		// touch: a tap (`onPointerUp` with a finger); entering and leaving are for the mouse.
		onPointerEnter: (e) => apply(id, "enter", e.pointerType),
		onPointerLeave: (e) => apply(id, "leave", e.pointerType),
		onPointerUp: withTouch ? (e) => apply(id, "tap", e.pointerType) : IGNORE_TOUCH,
		"data-enlargeable": "",
	};
}

/** `enlargeHandlers` for a component with a fixed card (or none: `null`). */
export function useEnlarge(id: CardId | null, withTouch = true): EnlargeHandlers | undefined {
	return useMemo(() => (id === null ? undefined : enlargeHandlers(id, withTouch)), [id, withTouch]);
}

/** Removes the card being read enlarged (the close button and the outside tap). */
export function closeEnlarged() {
	useTable.getState().setOver(null);
}

/** Is what was touched something that already knows how to be read enlarged (and must not close)? */
export const ENLARGEABLE_SELECTOR = "[data-enlargeable],[data-card],[data-closes-enlarged]";

/**
 * The click arriving after the tap that closed the reading does nothing: the
 * large card covered what was underneath ("Pass turn", life, draw) and the
 * person only wanted to close it. A single click, and only if it arrives soon.
 */
function swallowClick() {
	const swallow = (e: MouseEvent) => {
		e.stopPropagation();
		e.preventDefault();
		remove();
	};
	const remove = () => {
		window.removeEventListener("click", swallow, true);
		window.clearTimeout(timeout);
	};
	const timeout = window.setTimeout(remove, 700);
	window.addEventListener("click", swallow, true);
}

/**
 * A large card opened by **holding** comes out under the finger that is still down (on a phone it
 * takes almost the whole screen): the click on release would land on it and close it at once.
 */
export function swallowReleaseClick() {
	const release = () => {
		remove();
		swallowClick();
	};
	const remove = () => {
		window.removeEventListener("pointerup", release, true);
		window.removeEventListener("pointercancel", remove, true);
	};
	window.addEventListener("pointerup", release, true);
	window.addEventListener("pointercancel", remove, true);
}

/**
 * With a finger, tapping outside what is being read closes the reading, and that
 * tap does nothing else (`swallowClick`). Taps on something readable
 * (`ENLARGEABLE_SELECTOR`) do not close it: they change it.
 */
export function useCloseOnOutsideTap(isOpen: boolean, close: () => void) {
	useEffect(() => {
		if (!isOpen) return;
		const onDown = (e: globalThis.PointerEvent) => {
			if (hasHover(e.pointerType)) return;
			if (e.target instanceof Element && e.target.closest(ENLARGEABLE_SELECTOR)) return;
			swallowClick();
			close();
		};
		window.addEventListener("pointerdown", onDown, true);
		return () => window.removeEventListener("pointerdown", onDown, true);
	}, [isOpen, close]);
}

/** What is left free at the top (the table bar) and at the bottom of the screen, in px. */
const VERTICAL_MARGIN = 64;

/**
 * The width of the large view that fits in a window `windowHeight` px high: the
 * one from Settings, unless the card (63 × 88) does not fit top to bottom (a
 * phone in landscape measures ~411). `reserved`: what is needed underneath for
 * the status panel. Never below 120 px.
 */
export function enlargedWidth(width: number, windowHeight: number, reserved = 0): number {
	const fits = ((windowHeight - VERTICAL_MARGIN - reserved) * 63) / 88;
	return Math.max(120, Math.min(width, Math.floor(fits)));
}

/** The enlarged card's margin from the edges of a phone, in px. */
export const MOBILE_ENLARGE_MARGIN = 8;
/** The room left for the close X (outside the card) on a phone, in px. */
export const MOBILE_CLOSE_GAP = 48;
/** The width of the status panel beside the card, with the phone sideways, in px. */
export const ENLARGE_PANEL_WIDTH = 176;
/** What is reserved for the status panel under the card, with the phone upright, in px. */
const ENLARGE_PANEL_HEIGHT = 120;

/**
 * **The size of the enlarged card on a phone**: the whole card inside the screen,
 * at its aspect ratio (63 × 88), as large as fits. Sideways, the card takes the
 * height and the X (and the status panel, if any) go beside it; upright, it takes
 * the width and the X and the panel go underneath. This way the X never covers
 * the title. `faces`: 1, or 2 for a double-faced one (one next to the other).
 */
export function mobileEnlargedSize(
	windowWidth: number,
	windowHeight: number,
	horizontal: boolean,
	faces: number,
	withPanel: boolean,
): { width: number; height: number } {
	const m = MOBILE_ENLARGE_MARGIN;
	const gap = 8;
	const n = Math.max(1, faces);
	let width: number;
	let height: number;
	if (horizontal) {
		height = windowHeight - 2 * m;
		width = (height * 63) / 88;
		const free =
			windowWidth - 2 * m - MOBILE_CLOSE_GAP - (withPanel ? ENLARGE_PANEL_WIDTH + gap : 0);
		if (n * width + (n - 1) * gap > free) {
			width = (free - (n - 1) * gap) / n;
			height = (width * 88) / 63;
		}
	} else {
		width = (windowWidth - 2 * m - (n - 1) * gap) / n;
		height = (width * 88) / 63;
		const free = windowHeight - 2 * m - MOBILE_CLOSE_GAP - (withPanel ? ENLARGE_PANEL_HEIGHT : 0);
		if (height > free) {
			height = free;
			width = (height * 63) / 88;
		}
	}
	const a = Math.max(60, Math.floor(width));
	return { width: a, height: Math.floor((a * 88) / 63) };
}
