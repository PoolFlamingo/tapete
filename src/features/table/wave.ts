import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import { useTable } from "@/stores/table-store";
import { onEffect } from "./effects";

/**
 * **The untap wave** (screen only): when someone untaps everything, their permanents untap one
 * after another from left to right instead of all at once. Each card's transition gets a
 * delay by its place; whoever paints the card reads it with `useWave` and applies it only if
 * animations are on. A single card untapped by hand has no delay: it is not an `untapAll`.
 */
export const WAVE_STEP_MS = 30;
export const WAVE_MAX_MS = 400;
/** The delays are cleared a bit after the longest one, so later taps are immediate. */
const WAVE_HOLD_MS = 700;

/** The delay of each card, by the order of its `x` (30 ms per place, at most 400). */
export function waveDelays(cards: { id: CardId; x: number }[]): Record<CardId, number> {
	const out: Record<CardId, number> = {};
	[...cards]
		.sort((a, b) => a.x - b.x || a.id - b.id)
		.forEach((c, i) => {
			out[c.id] = Math.min(i * WAVE_STEP_MS, WAVE_MAX_MS);
		});
	return out;
}

type State = { delays: Record<CardId, number> };

export const useWave = create<State>(() => ({ delays: {} }));

let timer: ReturnType<typeof setTimeout> | undefined;

/** Puts a wave in place, to be cleared on its own. */
export function startWave(cards: { id: CardId; x: number }[]) {
	if (cards.length < 2) return;
	useWave.setState({ delays: waveDelays(cards) });
	clearTimeout(timer);
	timer = setTimeout(() => useWave.setState({ delays: {} }), WAVE_HOLD_MS);
}

/** Wired on loading: it listens to the bus for as long as the app lives. */
export function wireWave(positionOf: (id: CardId) => number | null) {
	return onEffect((e) => {
		if (e.kind !== "untapAll") return;
		const cards = e.cards.flatMap((id) => {
			const x = positionOf(id);
			return x === null ? [] : [{ id, x }];
		});
		startWave(cards);
	});
}

wireWave((id) => useTable.getState().cards[id]?.pos?.x ?? null);
