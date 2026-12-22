import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";
import type { GeneralView } from "@/bindings/GeneralView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";
import { type CardChanges, type CardSource, cardChanges } from "./card-changes";

/**
 * **The effects bus** (screen only). The engine knows nothing about animations: the
 * screen derives from each patch (`receivePatch`, one event) what is worth
 * showing and announces it here, and whoever paints (the life pill, the flash of a
 * number, later the draw and shuffle effects) subscribes. Three rules:
 *
 * - Effects only come from patches, never from a full view (starting, undoing,
 *   "Another game", a replay jump): there a change is not an event and nothing must play.
 * - Nothing here sends actions or changes the game: the log has the same events as before.
 * - With "Reduce animations" whoever listens shows the result without moving.
 */
export type TableEffect =
	| {
			kind: "life";
			player: PlayerId;
			/** What the number shown changed by (negative: lost). */
			delta: number;
			/** The number shown after the change. */
			total: number;
			/** The event that did it, who sent it (`null`: the table) and the turn it was in. */
			seq: number;
			actor: PlayerId | null;
			turn: number | null;
	  }
	| { kind: "draw"; player: PlayerId; n: number; cards: CardId[] }
	| { kind: "shuffle"; player: PlayerId }
	/** Someone casts something or puts an ability on the stack. */
	| { kind: "stack"; player: PlayerId }
	| { kind: "untapAll"; player: PlayerId; cards: CardId[] }
	/** What happened to each card: turned over, landed, created, died… (`card-changes.ts`). */
	| { kind: "cards"; player: PlayerId | null; changes: CardChanges };

type Listener = (e: TableEffect) => void;

const listeners = new Set<Listener>();

/** Subscribes to the effects; it returns how to unsubscribe. */
export function onEffect(l: Listener): () => void {
	listeners.add(l);
	return () => {
		listeners.delete(l);
	};
}

export function emitEffect(e: TableEffect): void {
	for (const l of [...listeners]) l(e);
}

/** The part of the table the life changes are read from. */
export type LifeSource = {
	players: Record<number, Pick<PlayerView, "life" | "team">>;
	general: Pick<GeneralView, "teams"> | null;
};

/** The life number a player sees: the team's, if they share it. */
export function shownLife(s: LifeSource, id: PlayerId): number | null {
	const j = s.players[id];
	if (!j) return null;
	const team = j.team != null ? s.general?.teams.find((t) => t.id === j.team) : undefined;
	return team?.sharedLife ?? j.life;
}

/**
 * Who's life number changed with this event and by how much. Only from an
 * `action` (an undo is a `restore` and is not announced as damage). Comparing the
 * number shown, and not looking at the kind of action, covers by itself life
 * gain and loss, "to everyone", drain, extort, commander damage and shared life.
 */
export function lifeChanges(
	before: LifeSource,
	after: LifeSource,
	ev: Pick<Event, "change">,
): { player: PlayerId; delta: number }[] {
	if (ev.change.type !== "action") return [];
	const out: { player: PlayerId; delta: number }[] = [];
	for (const key of Object.keys(after.players)) {
		const id = Number(key);
		const was = shownLife(before, id);
		const now = shownLife(after, id);
		if (was === null || now === null || was === now) continue;
		out.push({ player: id, delta: now - was });
	}
	return out;
}

/**
 * The effect of an event that does not need to compare views: drawing, shuffling and untapping
 * everything. The one who does it is whoever the action says (`perPlayer`) or whoever sent
 * the event; the table's own events (turn helpers) have no author, so they go for the
 * player whose turn it is (`turnPlayer`). A `restore` or any other change gives nothing: an
 * undo must not replay what it undoes.
 */
export function effectFor(
	ev: Pick<Event, "change" | "actor">,
	turnPlayer: PlayerId | null = null,
): TableEffect | null {
	if (ev.change.type !== "action") return null;
	let a: Action = ev.change.action;
	let player: PlayerId | null = ev.actor.type === "player" ? ev.actor.id : turnPlayer;
	if (a.type === "perPlayer") {
		player = a.player;
		a = a.action;
	}
	if (player === null) return null;
	switch (a.type) {
		case "draw":
			return a.n > 0 ? { kind: "draw", player, n: a.n, cards: [] } : null;
		case "shuffle":
			return { kind: "shuffle", player };
		case "abilityOnStack":
			return { kind: "stack", player };
		case "move":
			return a.to.zone.type === "common" && a.to.zone.zone === "stack" && a.cards.length > 0
				? { kind: "stack", player }
				: null;
		case "untapAll":
			return { kind: "untapAll", player, cards: [] };
		default:
			return null;
	}
}

/** What `announce` needs to know besides the two views and the event. */
export type AnnounceInfo = {
	/** The player whose turn it is. */
	turnPlayer?: PlayerId | null;
	/** The turn number. */
	turn?: number | null;
	/** The cards of the patch that arrived in the hand (draw) or got untapped (untap all). */
	drawn?: CardId[];
	untapped?: CardId[];
};

/** Announces everything a patch is worth showing. */
export function announce(
	before: LifeSource,
	after: LifeSource,
	ev: Pick<Event, "change" | "actor"> & Partial<Pick<Event, "seq">>,
	info: AnnounceInfo = {},
): void {
	for (const c of lifeChanges(before, after, ev)) {
		emitEffect({
			kind: "life",
			...c,
			total: shownLife(after, c.player) ?? 0,
			seq: Number(ev.seq ?? 0),
			actor: ev.actor.type === "player" ? ev.actor.id : null,
			turn: info.turn ?? null,
		});
	}
	const e = effectFor(ev, info.turnPlayer ?? null);
	if (!e) return;
	if (e.kind === "draw") emitEffect({ ...e, cards: info.drawn ?? [] });
	else if (e.kind === "untapAll") emitEffect({ ...e, cards: info.untapped ?? [] });
	else emitEffect(e);
}

/**
 * Announces what an event did to the cards. After `announce`: the ones being drawn already have
 * their turn to leave the library, and their flip goes with it.
 */
export function announceCards(
	before: CardSource,
	after: CardSource,
	patched: readonly CardId[],
	removed: readonly CardId[],
	ev: Pick<Event, "change" | "actor">,
): void {
	const changes = cardChanges(before, after, patched, removed, ev);
	if (changes) emitEffect({ kind: "cards", player: changes.player, changes });
}

/** The cards of a patch that were tapped and now are not. */
export function untappedIn(
	before: Record<number, Pick<CardView, "tapped">>,
	patchCards: Pick<CardView, "id" | "tapped">[],
): CardId[] {
	return patchCards.filter((c) => !c.tapped && before[c.id]?.tapped === true).map((c) => c.id);
}

/**
 * The cards of a patch that have just arrived in a player's hand (they were somewhere else, or
 * hidden, before): the ones that fly from the library. Only the face-up ones come in a patch.
 */
export function arrivedInHand(
	player: PlayerId,
	before: Record<number, Pick<CardView, "zone">>,
	patchCards: Pick<CardView, "id" | "zone">[],
): CardId[] {
	const inHand = (z: CardView["zone"] | undefined) =>
		z?.type === "owned" && z.zone === "hand" && z.player === player;
	return patchCards.filter((c) => inHand(c.zone) && !inHand(before[c.id]?.zone)).map((c) => c.id);
}
