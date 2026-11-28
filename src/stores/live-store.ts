import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * **Lo que los demás hacen ahora mismo** (E7): el cursor de cada jugador,
 * la carta que arrastra y los avisos con aro. Llega por datagramas, sin
 * garantías, y no se guarda ni toca la partida: si falta uno no pasa nada.
 * Cada dato lleva la hora local de cuando llegó, para que caduque.
 */
export type LiveGhost = {
	tablero: PlayerId;
	/** La carta que arrastra (`null`: solo el cursor). */
	carta: CardId | null;
	/** Las demás cartas que arrastra con ella (en pila). */
	mas: CardId[];
	/** Posición del motor, 0–10.000. */
	x: number;
	y: number;
	/** `performance.now()` de cuando llegó. */
	visto: number;
	/** Dónde estaba cada carta arrastrada cuando se empezó a ver el arrastre. */
	origenes: Record<number, Origin>;
};

/** Dónde está una carta en la mesa (zona y posición), para saber si ya se movió. */
export type Origin = { zona: string; x: number | null; y: number | null };

/** El sitio de una carta de la vista. */
export function originOf(c: { zona: unknown; pos: { x: number; y: number } | null }): Origin {
	return { zona: JSON.stringify(c.zona), x: c.pos?.x ?? null, y: c.pos?.y ?? null };
}

function sameOrigin(a: Origin, b: Origin): boolean {
	return a.zona === b.zona && a.x === b.x && a.y === b.y;
}

/**
 * Cuánto se sigue ocultando, como mucho, una carta recién soltada que aún no
 * se ha movido: hasta que llega su evento (en red, con un anfitrión lento,
 * puede tardar) o un rechazo (`olvidarSoltadas`). Con menos, la carta volvía
 * un momento a su sitio de antes y luego saltaba al nuevo.
 */
export const DROP_MS = 5000;

/**
 * Una carta que acaba de dejar de arrastrarse y aún se ve en su sitio de antes.
 * Si la soltó otro, también dónde: se sigue pintando ahí hasta que llega el
 * movimiento (`tablero` y `x`, `y` como un fantasma).
 */
export type DroppedCard = {
	hasta: number;
	origen: Origin;
	donde?: { tablero: PlayerId; x: number; y: number };
};

/** Si una carta soltada sigue en el sitio de antes (aún no ha llegado su movimiento). */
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
	/** `performance.now()` hasta el que se ve el aro. */
	hasta: number;
};

/** Cuánto se ve el aro de un aviso. */
export const PING_MS = 2000;
/** Cuánto se queda una carta arrastrada sin noticias suyas. */
export const CARD_MS = 1000;
/** Y un cursor quieto. */
export const CURSOR_MS = 5000;

type LiveStore = {
	fantasmas: Record<number, LiveGhost>;
	soltadas: Record<number, DroppedCard>;
	senales: LivePing[];
	/**
	 * Lo que hace `jugador`. `origenes` dice dónde está ahora cada carta que
	 * arrastra (solo se usa la primera vez que se la ve arrastrar).
	 */
	fantasma: (
		player: PlayerId,
		f: Omit<LiveGhost, "visto" | "mas" | "origenes"> & { mas?: CardId[] },
		now: number,
		origins?: Record<number, Origin>,
	) => void;
	/** Mis propias cartas que acabo de soltar: se ocultan en su sitio de antes hasta que se muevan. */
	soltar: (origins: Record<number, Origin>, now: number) => void;
	senal: (player: PlayerId, card: CardId | null, a: PlayerId | null, now: number) => void;
	/** Quita lo que ya caducó (y no cambia nada si no hay nada). */
	purgar: (now: number) => void;
	/** El movimiento no se hizo (rechazado): lo soltado vuelve a verse ya. */
	olvidarSoltadas: () => void;
	limpiar: () => void;
};

/** Si un fantasma ya no vale a la hora `ahora`. */
export function isExpired(f: LiveGhost, now: number): boolean {
	return now - f.visto > (f.carta === null ? CURSOR_MS : CARD_MS);
}

/** Las cartas que arrastra un fantasma. */
export function ghostCards(f: Pick<LiveGhost, "carta" | "mas">): CardId[] {
	return f.carta === null ? [] : [f.carta, ...f.mas];
}

/**
 * Si una carta se está arrastrando (por otro) o se acaba de soltar y sigue
 * en su sitio de antes: no se pinta ahí, que se ve el arrastre y no su
 * posición vieja. `actual` es el sitio de la carta ahora.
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
		// Lo que dejó de arrastrar (soltó, y el movimiento llega enseguida) sigue
		// oculto en su sitio de antes un momento.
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
