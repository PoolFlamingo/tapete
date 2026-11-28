import type { Milestone } from "@/bindings/Milestone";

/**
 * **The replay timeline logic** (H3): where "previous turn" and "next" lead and
 * how long to wait between two events when playing. Which game is at each point
 * is computed by Rust.
 */

/** The playback speeds. */
export const SPEEDS = [0.5, 1, 2, 4, 8] as const;

/** The longest wait between two events at speed 1, in ms. */
export const MAX_WAIT_MS = 1_500;
/** And the shortest, so that there is time to see how the cards move. */
export const MIN_WAIT_MS = 400;
/** How many points at most are animated at once; a bigger jump is made without moving anything. */
export const ANIMATABLE_JUMP = 3;

/**
 * How long to wait before the next event: the real gap between the two, clamped
 * and divided by the speed (without timestamps on the first).
 */
export function pauseBetween(
	before: number | undefined,
	after: number | undefined,
	speed: number,
): number {
	const gap = before === undefined || after === undefined ? 0 : Math.max(0, after - before);
	const base = Math.min(MAX_WAIT_MS, Math.max(MIN_WAIT_MS, gap));
	return Math.round(base / Math.max(0.1, speed));
}

/** The start of the turn before point `pos` (0 if there is none). */
export function previousMilestone(milestones: readonly Milestone[], pos: number): number {
	for (let i = milestones.length - 1; i >= 0; i--) {
		const h = milestones[i];
		if (h && h.pos < pos) return h.pos;
	}
	return 0;
}

/** The start of the turn after `pos` (the end if there is none). */
export function nextMilestone(
	milestones: readonly Milestone[],
	pos: number,
	total: number,
): number {
	return milestones.find((h) => h.pos > pos)?.pos ?? total;
}

/**
 * How long the cards' movement lasts when going from `from` to `to` (in ms; 0:
 * without animation). Rust only sends the game at each point, not the movement
 * in between: between two consecutive points the cards slide, and it is slightly
 * less than the minimum wait at that speed so that it finishes before the next
 * one.
 */
export function moveDuration(start: number, to: number, speed: number): number {
	const jump = Math.abs(to - start);
	if (jump === 0 || jump > ANIMATABLE_JUMP) return 0;
	return Math.max(40, Math.round((MIN_WAIT_MS * 0.9) / Math.max(0.1, speed)));
}

/**
 * The events the new view brings extra compared to the previous one, if it is a
 * short step forward (`max` or fewer): it is what "just happened" and has to
 * sound and be seen. Backwards, in a jump or unrelated to the previous one,
 * none.
 */
export function newEvents<E extends { seq: number }>(
	before: readonly E[],
	after: readonly E[],
	max = ANIMATABLE_JUMP,
): E[] {
	const last = before[before.length - 1]?.seq;
	let start = 0;
	if (last !== undefined) {
		const i = after.map((e) => e.seq).lastIndexOf(last);
		if (i < 0) return [];
		start = i + 1;
	}
	const added = after.slice(start);
	return added.length > max ? [] : added;
}
