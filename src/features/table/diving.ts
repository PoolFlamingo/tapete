import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";
import type { Gives } from "@/bindings/Gives";
import type { Lasts } from "@/bindings/Lasts";
import type { LinkedView } from "@/bindings/LinkedView";
import type { Table } from "@/stores/table-store";
import { withoutTemporary } from "./counters";
import { givesNothing } from "./linked/logic";

/**
 * **Diving** (pure logic): a creature that dives can't be blocked until it deals combat damage
 * while attacking. It is a state of the card, kept as a keyword counter, and 🛑 it is the engine
 * that ends it (`Change::Action.dealtDamage`): the screen only puts it, takes it off by hand and
 * says who has come to the surface.
 */
export const DIVING = "Diving";

const isDiving = (kind: string) => withoutTemporary(kind).toLowerCase() === "diving";

/** Whether the card dives now: by its own state or because an effect gives it. */
export function dives(c: CardView | undefined): boolean {
	return (
		c !== undefined &&
		(c.keywords.some(isDiving) || (c.linked ?? []).some((a) => a.traits.some(isDiving)))
	);
}

/** «It dives» and nothing else: that is the state itself, not an effect linked to anything. */
export function isOnlyDiving(gives: Gives, lasts: Lasts): boolean {
	return (
		lasts.type === "combatDamage" &&
		gives.traits.length > 0 &&
		gives.traits.every(isDiving) &&
		givesNothing({ ...gives, traits: [] })
	);
}

/** Whether diving is in this game: some card dives or its text makes something dive. */
export function divingIsPlayed(cards: Table["cards"]): boolean {
	return Object.values(cards).some(
		(c) =>
			dives(c) ||
			(c.origin?.info.offers ?? []).some(
				(o) => o.does.type !== "hold" && o.does.gives.traits.some(isDiving),
			),
	);
}

/** What brings these cards to the surface by hand: their state and the effects that give it. */
export function surfacing(
	ids: readonly CardId[],
	cards: Table["cards"],
	linked: readonly LinkedView[],
): Action[] {
	const out: Action[] = [];
	const kinds = new Set(ids.flatMap((id) => cards[id]?.keywords.filter(isDiving) ?? []));
	for (const keyword of kinds) {
		out.push({
			type: "keywordCounter",
			cards: ids.filter((id) => cards[id]?.keywords.includes(keyword)),
			keyword,
			value: false,
		});
	}
	for (const { effect } of linked) {
		const reached = ids.filter((id) =>
			cards[id]?.linked?.some((a) => a.effect === effect.id && a.traits.some(isDiving)),
		);
		if (reached.length > 0) {
			out.push({ type: "linkTargets", id: effect.id, add: [], remove: reached });
		}
	}
	return out;
}

type Seen = Pick<Table, "cards" | "general">;

/** My creatures that this event has brought to the surface by dealing their combat damage. */
export function surfacedBy(ev: Event, before: Seen, after: Seen, me: number | null): CardId[] {
	if (ev.change.type !== "action") return [];
	return (ev.change.dealtDamage ?? []).filter((id) => {
		const c = after.cards[id];
		return c !== undefined && c.controller === me && dives(before.cards[id]) && !dives(c);
	});
}

const attackers = (m: Seen): Set<CardId> =>
	new Set(
		(m.general?.arrows ?? []).flatMap((f) =>
			f.kind === "attack" && f.from.type === "card" ? [f.from.id] : [],
		),
	);

/**
 * My diving creatures whose attack was taken off the table by hand: that may be because it is
 * over or because it was a mistake, so it is asked.
 */
export function attackRemoved(ev: Event, before: Seen, after: Seen, me: number | null): CardId[] {
	if (ev.change.type !== "action") return [];
	const a = ev.change.action.type === "perPlayer" ? ev.change.action.action : ev.change.action;
	if (a.type !== "removeArrow" && a.type !== "removeArrows") return [];
	const still = attackers(after);
	return [...attackers(before)].filter((id) => {
		const c = after.cards[id];
		return c?.controller === me && !still.has(id) && dives(c);
	});
}
