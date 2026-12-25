import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";
import type { ImageRef } from "@/bindings/ImageRef";
import type { PlayerId } from "@/bindings/PlayerId";
import type { ZoneRef } from "@/bindings/ZoneRef";
import type { ZoneView } from "@/bindings/ZoneView";
import { sideOf, visibleFace } from "./faces";
import { ptOf } from "./pt";

/**
 * **What happened to each card with an event** (screen only, pure): which ones turned over,
 * landed on the battlefield, were created, died or got counters. It compares what this viewer
 * saw before with what they see now, and nothing else:
 *
 * - 🛑 **It never knows more than the viewer.** The outgoing side of a card is the one they
 *   were already seeing; of a card they did not know, its back. So an animation made from this
 *   cannot show a face to somebody who is not allowed to see it.
 * - 🛑 **A new image is not a new side.** What is compared is which side is up (`sideOf`), so
 *   switching to the originals in my language or an image that arrives late turns nothing over.
 * - Only from an `action`: an undo is a `restore` and must not replay what it undoes.
 */
export type FlipKind =
	/** Face down or face up. */
	| "turn"
	/** Another face of the same card. */
	| "transform"
	/** A card this viewer did not know shows its face. */
	| "reveal";

export type CardFlip = {
	id: CardId;
	kind: FlipKind;
	/** The side that was seen until now. */
	from: ImageRef;
	/** The hidden zone it came out of (`zoneKey`), if it did. */
	source: string | null;
};

export type CardExit = {
	id: CardId;
	/** What was seen of it. */
	image: ImageRef;
	/** The zone it went to (`zoneKey`), or `null` if it stopped existing. */
	to: string | null;
};

export type CardChanges = {
	/** Who did it (`null`: the table). */
	player: PlayerId | null;
	/** They come from drawing: they fly from the library one after another. */
	drawing: boolean;
	flips: CardFlip[];
	/** Cards that arrived on a battlefield from another zone. */
	landed: { id: CardId; commander: boolean }[];
	/** New tokens, and the card they come out of, if it is known. */
	created: { id: CardId; from: CardId | null }[];
	buried: CardId[];
	exiled: CardId[];
	/** Counters and power/toughness that changed on battlefield cards. */
	bumped: { id: CardId; counters: string[]; pt: boolean }[];
	/** Cards that were in view and are not painted any more: they went under a pile or away. */
	left: CardExit[];
};

/** The part of the table this is read from. */
export type CardSource = {
	cards: Record<number, CardView>;
	zones: Record<string, Pick<ZoneView, "count" | "cards">>;
};

/** Events where what a viewer knows changes without any card being touched. */
const NOTHING_MOVES: ReadonlySet<Action["type"]> = new Set([
	"mulligan",
	"keepHand",
	"restart",
	"look",
	"search",
	"stopLooking",
	"controlTurn",
]);

const keyOf = (z: ZoneRef) => (z.type === "owned" ? `${z.player}:${z.zone}` : `c:${z.zone}`);
const isIn = (z: ZoneRef, zone: string) => z.type === "owned" && z.zone === zone;

/** The action of an event, without its «on behalf of», and whoever it is credited to. */
function actionOf(ev: Pick<Event, "change" | "actor">): [Action, PlayerId | null] | null {
	if (ev.change.type !== "action") return null;
	const a = ev.change.action;
	const player = ev.actor.type === "player" ? ev.actor.id : null;
	return a.type === "perPlayer" ? [a.action, a.player] : [a, player];
}

/** The hidden zone of `owner` that lost cards with the event, the library first. */
function hiddenSource(before: CardSource, after: CardSource, owner: PlayerId): string | null {
	for (const zone of ["library", "hand"]) {
		const k = `${owner}:${zone}`;
		if ((before.zones[k]?.count ?? 0) > (after.zones[k]?.count ?? 0)) return k;
	}
	return null;
}

/** The hidden zone of `owner` that got cards with the event. */
function hiddenTarget(before: CardSource, after: CardSource, owner: PlayerId): string | null {
	for (const zone of ["library", "hand"]) {
		const k = `${owner}:${zone}`;
		if ((after.zones[k]?.count ?? 0) > (before.zones[k]?.count ?? 0)) return k;
	}
	return null;
}

/** Whether a card is painted by itself: on a battlefield, in a hand, on the stack or on top of a pile. */
function isPainted(c: CardView, t: CardSource): boolean {
	if (c.zone.type === "common") return c.zone.zone === "stack";
	if (c.zone.zone === "battlefield" || c.zone.zone === "hand") return true;
	const pile = t.zones[keyOf(c.zone)]?.cards;
	return pile?.[pile.length - 1] === c.id;
}

/** The card a new token comes out of: the pile it is taken from or the card it copies. */
function parentOf(a: Action, c: CardView, before: CardSource): CardId | null {
	const id =
		a.type === "takeFromPile" || a.type === "detach" || a.type === "attackFromPile"
			? a.pile
			: a.type === "tokenCopy" && a.cards.length === 1
				? (a.cards[0] ?? null)
				: c.copyOf;
	return id !== null && before.cards[id] ? id : null;
}

/** The counters whose number is not the same. */
function changedCounters(a: CardView, b: CardView): string[] {
	const kinds = new Set([...Object.keys(a.counters), ...Object.keys(b.counters)]);
	return [...kinds].filter((k) => (a.counters[k] ?? 0) !== (b.counters[k] ?? 0));
}

/**
 * What the event did to the cards in `patched` (the ones the patch brings) and `removed` (the
 * ones that stop being visible). `null` if there is nothing to show.
 */
export function cardChanges(
	before: CardSource,
	after: CardSource,
	patched: readonly CardId[],
	removed: readonly CardId[],
	ev: Pick<Event, "change" | "actor">,
): CardChanges | null {
	const done = actionOf(ev);
	if (!done || NOTHING_MOVES.has(done[0].type)) return null;
	const [action, player] = done;
	const out: CardChanges = {
		player,
		drawing: action.type === "draw",
		flips: [],
		landed: [],
		created: [],
		buried: [],
		exiled: [],
		bumped: [],
		left: [],
	};
	for (const id of patched) {
		const b = before.cards[id];
		const a = after.cards[id];
		if (!a) continue;
		const onField = isIn(a.zone, "battlefield");
		const moved = !b || keyOf(b.zone) !== keyOf(a.zone);
		const side = sideOf(a);

		if (!b && a.isToken && onField) {
			out.created.push({ id, from: parentOf(action, a, before) });
			continue;
		}
		if (b) {
			const was = sideOf(b);
			if (was !== side) {
				// Going back to the front on leaving the battlefield is not a transformation.
				const transforms = was !== "back" && side !== "back" && !moved;
				out.flips.push({
					id,
					kind: transforms ? "transform" : "turn",
					from: visibleFace(b),
					source: null,
				});
			}
		} else if (side !== "back" && !(isIn(a.zone, "library") && !a.revealed)) {
			const stays = isIn(a.zone, "library") || (isIn(a.zone, "hand") && !out.drawing);
			out.flips.push({
				id,
				kind: "reveal",
				from: a.back,
				source: stays ? null : hiddenSource(before, after, a.owner),
			});
		}
		if (onField && moved && !(b && isIn(b.zone, "battlefield"))) {
			out.landed.push({ id, commander: side !== "back" && a.origin?.info.isCommander === true });
		}
		if (moved && isIn(a.zone, "graveyard")) out.buried.push(id);
		if (moved && isIn(a.zone, "exile")) out.exiled.push(id);
		if (b && onField && !moved) {
			const counters = changedCounters(b, a);
			const [p, q] = [ptOf(b), ptOf(a)];
			const pt = q !== null && (p?.f !== q.f || p?.r !== q.r) && isHidden(b) === isHidden(a);
			if (counters.length > 0 || pt) out.bumped.push({ id, counters, pt });
		}
		if (b && moved && isPainted(b, before) && !isPainted(a, after)) {
			out.left.push({ id, image: visibleFace(b), to: keyOf(a.zone) });
		}
	}
	for (const id of removed) {
		const b = before.cards[id];
		if (!b || !isPainted(b, before)) continue;
		out.left.push({
			id,
			image: visibleFace(b),
			to: b.isToken ? null : hiddenTarget(before, after, b.owner),
		});
	}
	const some =
		out.flips.length > 0 ||
		out.landed.length > 0 ||
		out.created.length > 0 ||
		out.buried.length > 0 ||
		out.exiled.length > 0 ||
		out.bumped.length > 0 ||
		out.left.length > 0;
	return some ? out : null;
}

/** Whether this viewer knows the card: its power is not «new» just because it is seen now. */
const isHidden = (c: CardView) => sideOf(c) === "back";
