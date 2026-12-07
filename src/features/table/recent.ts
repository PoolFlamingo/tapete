import type { CardId } from "@/bindings/CardId";
import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";
import { eventCategory } from "./event-categories";
import { visibleInLog } from "./log-logic";

/**
 * **What has just happened at each seat** (screen only). It is computed from the log, not from
 * the effects bus: it has to work with "Reduce animations" and after a full view (reconnecting,
 * undoing), where the log is what is left. An event counts for whoever did it (`actor`) and only
 * if the log shows it (`visibleInLog`) and it is something that is *played*: chat, undoing and the
 * table's own events (turn helpers) say nothing about what a player did.
 */
export const RECENT_CARDS = 3;

/** The player an event is credited to, or `null` if it does not count as something played. */
export function playedBy(ev: Event): PlayerId | null {
	if (ev.actor.type !== "player" || !visibleInLog(ev)) return null;
	// Moving the phases marker is bookkeeping, not a play: it would hide what they really did.
	if (ev.change.type === "action" && ev.change.action.type === "setStep") return null;
	const cat = eventCategory(ev);
	if (cat === "chat" || cat === "undo" || cat === "sparring") return null;
	return ev.actor.id;
}

/** The cards an event touches (the ones that shine). */
export function cardsOf(ev: Event): CardId[] {
	if (ev.change.type !== "action") return [];
	let a = ev.change.action;
	if (a.type === "perPlayer") a = a.action;
	const r = a as { cards?: unknown; card?: unknown };
	if (Array.isArray(r.cards)) return r.cards.filter((x): x is number => typeof x === "number");
	return typeof r.card === "number" ? [r.card] : [];
}

export type Recent = {
	/** The last thing the player did, if anything. */
	last: Event | null;
	/** The last cards they touched, the latest first, up to `RECENT_CARDS`. */
	cards: CardId[];
};

const NONE: Recent = { last: null, cards: [] };

/** What each player did last, in one pass over the log. */
export function recentBySeat(log: readonly Event[]): Record<PlayerId, Recent> {
	const out: Record<PlayerId, Recent> = {};
	for (let i = log.length - 1; i >= 0; i--) {
		const ev = log[i];
		if (!ev) continue;
		const who = playedBy(ev);
		if (who === null) continue;
		const r = out[who] ?? { last: null, cards: [] };
		out[who] = r;
		r.last ??= ev;
		for (const c of cardsOf(ev).reverse()) {
			if (r.cards.length < RECENT_CARDS && !r.cards.includes(c)) r.cards.push(c);
		}
	}
	return out;
}

let cachedLog: readonly Event[] | null = null;
let cached: Record<PlayerId, Recent> = {};

/** `recentBySeat` memoized by the log's identity: a thousand cards ask and it is computed once. */
export function recentOf(log: readonly Event[]): Record<PlayerId, Recent> {
	if (cachedLog !== log) {
		cachedLog = log;
		cached = recentBySeat(log);
	}
	return cached;
}

/** What one player did last. */
export function recentFor(log: readonly Event[], player: PlayerId): Recent {
	return recentOf(log)[player] ?? NONE;
}

/** Whether a card is one of the last of someone other than `me` (the ones that shine). */
export function isRecentCard(log: readonly Event[], id: CardId, me: PlayerId | null): boolean {
	for (const [who, r] of Object.entries(recentOf(log))) {
		if (Number(who) !== me && r.cards.includes(id)) return true;
	}
	return false;
}

/**
 * What others did after event `seq` (the moment the window lost focus): how many things and the
 * first one, to open the log there. What I did myself does not count.
 */
export function missedSince(
	log: readonly Event[],
	seq: number,
	me: PlayerId | null,
): { count: number; first: number | null } {
	let count = 0;
	let first: number | null = null;
	for (const ev of log) {
		if (Number(ev.seq) <= seq) continue;
		const who = playedBy(ev);
		if (who === null || who === me) continue;
		count++;
		first ??= Number(ev.seq);
	}
	return { count, first };
}
