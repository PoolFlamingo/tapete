import { type RefObject, useLayoutEffect } from "react";
import type { CardId } from "@/bindings/CardId";
import { useReplay } from "@/stores/replay-store";
import { useNoAnimations } from "./fps";

/**
 * **Animating a card's change of place** (FLIP): where each card was on screen
 * the last time it was painted is noted and, if it appears elsewhere (another
 * zone, another position), it is animated from there. It also applies to what
 * the engine moves (draw, mill, arrange). With "Reduce animations", nothing.
 *
 * Places are noted by **scope**: the big board and each kind of miniature have
 * their own scale, and a place from one is no use in another.
 */
const lastPositions = new Map<string, { x: number; y: number; t: number }>();
export const DURATION = 180;
/**
 * The cards that have just been dragged (here or by someone else): they were
 * already seen going to their place, so when the move arrives they are not
 * animated again from where they were.
 */
const dragTimes = new Map<CardId, number>();
const DRAG_GRACE_MS = 1500;

/** Notes that these cards are being dragged (or have just been dropped). */
export function markDragged(ids: CardId[]) {
	const t = performance.now();
	for (const id of ids) dragTimes.set(id, t);
}
/** A place noted longer ago than this no longer counts (the card went to a hidden zone). */
const EXPIRES_MS = 5000;

const key = (scope: string, id: CardId) => `${scope}:${id}`;

/**
 * The cards that have just been drawn and how long each one waits to leave the library. While
 * they fly they turn over, from their back to their face: that is `card-plane.tsx`, with this
 * same delay and duration.
 */
const drawn = new Map<CardId, number>();
export const DRAW_DURATION = 340;
const DRAW_STAGGER = 70;
/** Drawing many does not take longer: from here on they leave closer together. */
const DRAW_SPREAD_MS = 560;

/** How long the `i`-th of `n` cards waits before leaving the library. */
export function drawDelay(i: number, n: number): number {
	return Math.round(i * Math.min(DRAW_STAGGER, DRAW_SPREAD_MS / Math.max(1, n)));
}

/** The wait of a card that is about to fly from the library (`null`: it was not drawn). */
export function pendingDraw(id: CardId): number | null {
	return drawn.get(id) ?? null;
}

/**
 * Where the drawn cards come from: the library. A card that was hidden has no place noted
 * (it was not painted), so it is given the library's, and `useFlip` makes it fly from there
 * when it appears in the hand. The first ones leave first.
 */
export function seedDraw(ids: CardId[], from: { x: number; y: number }) {
	const t = performance.now();
	ids.forEach((id, i) => {
		lastPositions.set(key("", id), { ...from, t });
		drawn.set(id, drawDelay(i, ids.length));
	});
}

/**
 * A card that comes out of a pile whose cards are not painted (the library, a hand that is not
 * seen): its place is that of the pile.
 */
export function seedPlace(id: CardId, from: { x: number; y: number }) {
	lastPositions.set(key("", id), { ...from, t: performance.now() });
}

/** The scales a card can be painted at: the big board and the two kinds of miniature. */
const SCOPES = ["", "enlarge", "mini"];

/** `id` comes out of `parent` (a token of its pile, a copy of its original), at every scale. */
export function seedFrom(id: CardId, parent: CardId) {
	const t = performance.now();
	for (const scope of SCOPES) {
		const p = lastPositions.get(key(scope, parent));
		if (p) lastPositions.set(key(scope, id), { ...p, t });
	}
}

/**
 * Forgets where each card was: after switching boards or jumping in a replay,
 * what came before is not where the current cards come from.
 */
export function forgetPositions() {
	lastPositions.clear();
}

/**
 * How long (ms) sliding a card takes in a replay: 0 if there is no replay, if
 * the step is a big jump or if the system asks not to animate. Rust sends the
 * game at each point without the movement in between; the smoothness is added by
 * the screen.
 */
export function useSlide(): number {
	const replaying = useReplay((s) => s.isActive !== null);
	const ms = useReplay((s) => s.animateMs);
	const reduceMotion = useNoAnimations();
	return replaying && !reduceMotion ? ms : 0;
}

export type FlipOptions = {
	/** Another duration (the replay slides more slowly than the game). */
	duration?: number;
	/** Which scale the place belongs to (`""`: the big board). */
	scope?: string;
	/**
	 * The noted place does not expire: in a replay a card may stay still for a long
	 * time and its move to the graveyard also has to be seen.
	 */
	noExpiry?: boolean;
};

export function useFlip(
	id: CardId,
	ref: RefObject<HTMLElement | null>,
	active: boolean,
	positionKey: unknown,
	{ duration = DURATION, scope = "", noExpiry = false }: FlipOptions = {},
) {
	useLayoutEffect(() => {
		const el = ref.current;
		if (!el) return;
		const r = el.getBoundingClientRect();
		const now = { x: r.left + r.width / 2, y: r.top + r.height / 2, t: performance.now() };
		const k = key(scope, id);
		const before = lastPositions.get(k);
		lastPositions.set(k, now);
		const dragTime = dragTimes.get(id);
		if (dragTime !== undefined) {
			if (now.t - dragTime <= DRAG_GRACE_MS) {
				dragTimes.delete(id);
				return;
			}
			dragTimes.delete(id);
		}
		if (!active || !before || (!noExpiry && now.t - before.t > EXPIRES_MS)) return;
		const dx = before.x - now.x;
		const dy = before.y - now.y;
		if (Math.abs(dx) < 2 && Math.abs(dy) < 2) return;
		const wait = drawn.get(id);
		if (wait !== undefined && scope === "") {
			drawn.delete(id);
			el.animate([{ translate: `${dx}px ${dy}px` }, { translate: "0 0" }], {
				duration: DRAW_DURATION,
				delay: wait,
				easing: "cubic-bezier(.2,.8,.2,1)",
				fill: "backwards",
			});
			return;
		}
		el.animate([{ translate: `${dx}px ${dy}px` }, { translate: "0 0" }], {
			duration: duration,
			easing: duration === DURATION ? "cubic-bezier(.2,.8,.2,1)" : "ease-in-out",
		});
	}, [id, active, positionKey, ref, duration, scope, noExpiry]);
}

/** Notes the place of a card that is going to stop being painted (for the next one). */
export function trackElement(id: CardId, el: HTMLElement | null) {
	if (!el) return;
	const r = el.getBoundingClientRect();
	lastPositions.set(key("", id), {
		x: r.left + r.width / 2,
		y: r.top + r.height / 2,
		t: performance.now(),
	});
}
