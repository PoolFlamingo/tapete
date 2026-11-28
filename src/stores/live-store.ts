import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * **What the others are doing right now** (E7): each player's cursor, the card they drag and
 * the ringed pings. It arrives by datagrams, without guarantees, and is neither saved nor
 * touches the game: if one is missing nothing happens. Each piece of data carries the local
 * time of arrival, so that it expires.
 */
export type LiveGhost = {
	tablero: PlayerId;
	/** The card being dragged (`null`: just the cursor). */
	carta: CardId | null;
	/** The other cards dragged along with it (in a pile). */
	mas: CardId[];
	/** Engine position, 0–10,000. */
	x: number;
	y: number;
	/** `performance.now()` of when it arrived. */
	visto: number;
	/** Where each dragged card was when the drag was first seen. */
	origenes: Record<number, Origin>;
};

/** Where a card is on the table (zone and position), to know whether it has already moved. */
export type Origin = { zona: string; x: number | null; y: number | null };

/** The spot of a card in the view. */
export function originOf(c: { zona: unknown; pos: { x: number; y: number } | null }): Origin {
	return { zona: JSON.stringify(c.zona), x: c.pos?.x ?? null, y: c.pos?.y ?? null };
}

function sameOrigin(a: Origin, b: Origin): boolean {
	return a.zona === b.zona && a.x === b.x && a.y === b.y;
}

/**
 * How long, at most, a just-dropped card that has not moved yet keeps being hidden: until its
 * event arrives (online, with a slow host, it may take a while) or a rejection
 * (`olvidarSoltadas`). With less, the card went back to its old spot for a moment and then
 * jumped to the new one.
 */
export const DROP_MS = 5000;

/**
 * A card that has just stopped being dragged and is still seen in its old spot. If someone else
 * dropped it, also where: it keeps being painted there until the move arrives (`tablero` and
 * `x`, `y` like a ghost).
 */
export type DroppedCard = {
	hasta: number;
	origen: Origin;
	donde?: { tablero: PlayerId; x: number; y: number };
};

/** Whether a dropped card is still in its old spot (its move has not arrived yet). */
export function dropStillHolds(
	s: DroppedCard,
	c: { zona: unknown; pos: { x: number; y: number } | null },
) {
	return sameOrigin(s.origen, originOf(c));
}

export type LivePing = {
	id: number;
	jugador: PlayerId;
	carta: CardId | null;
	a: PlayerId | null;
	/** `performance.now()` until which the ring is shown. */
	hasta: number;
};

/** How long a ping's ring is shown. */
export const PING_MS = 2000;
/** How long a dragged card stays without news of it. */
export const CARD_MS = 1000;
/** And a still cursor. */
export const CURSOR_MS = 5000;

type LiveStore = {
	fantasmas: Record<number, LiveGhost>;
	soltadas: Record<number, DroppedCard>;
	senales: LivePing[];
	/**
	 * What `jugador` does. `origins` says where each card they drag is now (only used the first
	 * time it is seen being dragged).
	 */
	fantasma: (
		player: PlayerId,
		f: Omit<LiveGhost, "visto" | "mas" | "origenes"> & { mas?: CardId[] },
		now: number,
		origins?: Record<number, Origin>,
	) => void;
	/** My own cards that I have just dropped: they are hidden in their old spot until they move. */
	soltar: (origins: Record<number, Origin>, now: number) => void;
	senal: (player: PlayerId, card: CardId | null, a: PlayerId | null, now: number) => void;
	/** Removes what has already expired (and changes nothing if there is nothing). */
	purgar: (now: number) => void;
	/** The move was not made (rejected): what was dropped is shown again right away. */
	olvidarSoltadas: () => void;
	limpiar: () => void;
};

/** Whether a ghost is no longer valid at time `now`. */
export function isExpired(f: LiveGhost, now: number): boolean {
	return now - f.visto > (f.carta === null ? CURSOR_MS : CARD_MS);
}

/** The cards a ghost drags. */
export function ghostCards(f: Pick<LiveGhost, "carta" | "mas">): CardId[] {
	return f.carta === null ? [] : [f.carta, ...f.mas];
}

/**
 * Whether a card is being dragged (by someone else) or has just been dropped and is still in
 * its old spot: it is not painted there, since what shows is the drag and not its old
 * position. `current` is the card's spot now.
 */
export function isInFlight(
	s: Pick<LiveStore, "fantasmas" | "soltadas">,
	id: CardId,
	current: () => Origin,
): boolean {
	for (const f of Object.values(s.fantasmas)) {
		if (f.carta === id || f.mas.includes(id)) return true;
	}
	const dropped = s.soltadas[id];
	return dropped !== undefined && sameOrigin(dropped.origen, current());
}

let nextNumber = 1;

export const useLive = create<LiveStore>((set, get) => ({
	fantasmas: {},
	soltadas: {},
	senales: [],
	fantasma: (player, f, now, origins = {}) => {
		const previous = get().fantasmas[player];
		const next = { ...f, mas: f.mas ?? [] };
		const cards = ghostCards(next);
		const placements: Record<number, Origin> = {};
		for (const id of cards) {
			const o = previous?.origenes[id] ?? origins[id];
			if (o) placements[id] = o;
		}
		// What they stopped dragging (dropped, and the move arrives right away) stays hidden in its
		// old spot for a moment.
		const drops = { ...get().soltadas };
		for (const id of previous ? ghostCards(previous) : []) {
			const o = previous?.origenes[id];
			if (o && previous && !cards.includes(id)) {
				drops[id] = {
					hasta: now + DROP_MS,
					origen: o,
					donde: { tablero: previous.tablero, x: previous.x, y: previous.y },
				};
			}
		}
		for (const id of cards) delete drops[id];
		set({
			fantasmas: { ...get().fantasmas, [player]: { ...next, visto: now, origenes: placements } },
			soltadas: drops,
		});
	},
	olvidarSoltadas: () => set({ soltadas: {} }),
	soltar: (origins, now) => {
		const drops = { ...get().soltadas };
		for (const [id, origin] of Object.entries(origins)) {
			drops[Number(id)] = { hasta: now + DROP_MS, origen: origin };
		}
		set({ soltadas: drops });
	},
	senal: (player, card, a, now) =>
		set({
			senales: [
				...get().senales.filter((s) => s.hasta > now),
				{ id: nextNumber++, jugador: player, carta: card, a, hasta: now + PING_MS },
			],
		}),
	purgar: (now) => {
		const { fantasmas: ghosts, senales: pings, soltadas: drops } = get();
		const liveGhosts = Object.entries(ghosts).filter(([, f]) => !isExpired(f, now));
		const activePings = pings.filter((s) => s.hasta > now);
		const activeDrops = Object.entries(drops).filter(([, x]) => x.hasta > now);
		if (
			liveGhosts.length === Object.keys(ghosts).length &&
			activePings.length === pings.length &&
			activeDrops.length === Object.keys(drops).length
		) {
			return;
		}
		set({
			fantasmas: Object.fromEntries(liveGhosts),
			senales: activePings,
			soltadas: Object.fromEntries(activeDrops),
		});
	},
	limpiar: () => set({ fantasmas: {}, senales: [], soltadas: {} }),
}));
