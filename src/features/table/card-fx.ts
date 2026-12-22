import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import type { ImageRef } from "@/bindings/ImageRef";
import type { PlayerId } from "@/bindings/PlayerId";
import type { CardChanges, FlipKind } from "./card-changes";
import { onEffect } from "./effects";
import { DRAW_DURATION, DURATION, pendingDraw, seedFrom, seedPlace } from "./flip";
import { noAnimations } from "./fps";
import { playSound } from "./sounds";

/**
 * **What each card has to show right now** (screen only): the effects of the last event, ready
 * for whoever paints the card (`card-plane.tsx`) to play them. It is filled from the effects bus,
 * so undoing, reconnecting or jumping in a replay fill nothing, and it empties by itself.
 *
 * 🛑 **How long things take** is decided here, and by how often they are seen: what happens a
 * hundred times in a game (a land, a counter) is over in the time the card takes to slide; only
 * what is rare (transforming, a commander) may take longer. The gleam that crosses a card when it
 * lands goes past that time on purpose: it is only light, over a card that is already still. And
 * an event that touches many cards is one wave, never forty performances.
 */

/** Turning face down or up, and a hidden card that shows its face. */
export const FLIP_MS = 300;
/** Transforming takes a bit longer: the card becomes something else. */
export const TRANSFORM_MS = 380;
/** Settling on the playmat after the slide. */
export const LAND_MS = 160;
/** And a commander, which arrives a few times in a whole game. */
export const COMMANDER_LAND_MS = 260;
/** The gleam that crosses a card that has transformed or landed. */
export const GLEAM_MS = 420;
/** A token appearing. */
export const MINT_MS = 220;
/** The dark of the graveyard and the white of exile. */
export const BURY_MS = 320;
export const EXILE_MS = 400;

/** An effect that is not painted by then is not played any more (its moment has gone). */
export const FRESH_MS = 700;
/** When what was shown is forgotten: after the longest one. */
const HOLD_MS = 1900;
/** The most cards an event animates one by one; the rest are already in place. */
export const MAX_CARDS = 12;
/** What the cards of an event are spread over, and the most between two of them. */
const SPREAD_MS = 240;
const STEP_MS = 40;

/** The wait of the `i`-th of `n` cards: an event with many does not take longer. */
export function staggerDelay(i: number, n: number): number {
	return Math.round(i * Math.min(STEP_MS, SPREAD_MS / Math.max(1, n)));
}

export type CardFx = {
	/** `performance.now()` of the event. */
	at: number;
	/** Whoever did it. */
	player: PlayerId | null;
	delay: number;
	flip?: { from: ImageRef; kind: FlipKind; duration: number };
	/** `gleam`: what its gleam waits for after landing (they arrive at once and shine in a wave). */
	land?: { commander: boolean; gleam: number };
	mint?: true;
	tint?: "graveyard" | "exile";
};

/** The effects of an event by card, with the ones that go past `MAX_CARDS` left out. */
export function fxFrom(
	ch: CardChanges,
	at: number,
	drawDelayOf: (id: CardId) => number | null = () => null,
): Record<CardId, CardFx> {
	const out: Record<CardId, CardFx> = {};
	const n = new Set([...ch.flips.map((f) => f.id), ...ch.created.map((c) => c.id)]).size;
	let i = 0;
	const fx = (id: CardId, delay: number | null = null): CardFx | null => {
		const known = out[id];
		if (known) return known;
		if (Object.keys(out).length >= MAX_CARDS) return null;
		const fresh: CardFx = { at, player: ch.player, delay: delay ?? staggerDelay(i++, n) };
		out[id] = fresh;
		return fresh;
	};
	for (const f of ch.flips) {
		const wait = ch.drawing ? drawDelayOf(f.id) : null;
		const x = fx(f.id, wait);
		if (!x) continue;
		const duration =
			wait !== null ? DRAW_DURATION : f.kind === "transform" ? TRANSFORM_MS : FLIP_MS;
		x.flip = { from: f.from, kind: f.kind, duration };
	}
	for (const c of ch.created) {
		const x = fx(c.id);
		if (x) x.mint = true;
	}
	// These arrive sliding, all at once: only the flips and the tokens go one after another.
	ch.landed.forEach((l, k) => {
		const x = fx(l.id, 0);
		if (x) x.land = { commander: l.commander, gleam: staggerDelay(k, ch.landed.length) };
	});
	for (const id of ch.buried) {
		const x = fx(id, 0);
		if (x) x.tint = "graveyard";
	}
	for (const id of ch.exiled) {
		const x = fx(id, 0);
		if (x) x.tint = "exile";
	}
	return out;
}

export const useCardFx = create<Record<number, CardFx>>(() => ({}));

/** The counters and the power/toughness that have just changed on a card (`badges.tsx`). */
export type Bump = { at: number; counters: string[]; pt: boolean };
export const useBumps = create<Record<number, Bump>>(() => ({}));

/** Forgets the ones of that moment that nothing newer has replaced. */
function forget<T extends { at: number }>(
	all: Record<number, T>,
	ids: Iterable<number>,
	at: number,
): Record<number, T> {
	const rest = { ...all };
	for (const id of ids) if (rest[id]?.at === at) delete rest[id];
	return rest;
}

/** The center of a zone of the big board, if it is painted. */
export function zoneCenter(zone: string): { x: number; y: number } | null {
	const el = document.querySelector<HTMLElement>(`[data-zone-slot="${zone}"]`);
	if (!el) return null;
	const r = el.getBoundingClientRect();
	return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
}

/** Leaves ready what an event did to the cards. */
export function showChanges(ch: CardChanges) {
	// The commander is heard also without animations: a sound does not move anything.
	if (ch.landed.some((l) => l.commander)) playSound("commander");
	if (noAnimations()) return;
	const at = performance.now();
	if (!ch.drawing) {
		for (const f of ch.flips) {
			const from = f.source === null ? null : zoneCenter(f.source);
			if (from) seedPlace(f.id, from);
		}
	}
	for (const c of ch.created) if (c.from !== null) seedFrom(c.id, c.from);

	const fx = fxFrom(ch, at, pendingDraw);
	const ids = Object.keys(fx).map(Number);
	if (ids.length > 0) {
		useCardFx.setState(fx);
		setTimeout(() => useCardFx.setState(forget(useCardFx.getState(), ids, at), true), HOLD_MS);
	}
	if (ch.bumped.length > 0) {
		const bumps: Record<number, Bump> = {};
		for (const b of ch.bumped) bumps[b.id] = { at, counters: b.counters, pt: b.pt };
		const bumped = ch.bumped.map((b) => b.id);
		useBumps.setState(bumps);
		setTimeout(() => useBumps.setState(forget(useBumps.getState(), bumped, at), true), HOLD_MS);
	}
}

// Wired on loading, like the untap wave (`wave.ts`): it listens for as long as the app lives.
onEffect((e) => {
	if (e.kind === "cards") showChanges(e.changes);
});

/** How long the slide that brings the card takes, before it settles. */
export const SLIDE_MS = DURATION;
