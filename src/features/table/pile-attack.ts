import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { Table } from "@/stores/table-store";
import { ptOf } from "./pt";
import { attacksTeammate } from "./teams";

/**
 * **Attacking with a pile** (pure logic): together against one target, or split between several
 * (`attackFromPile`, one event). A pile of tokens is one card with an `amount` and its arrow is
 * of all of them; in one of real cards each has its own arrow.
 */

type Cards = Record<CardId, CardView | undefined>;

/** The cards that attack when `id` does «together»: itself and the creatures piled under it. */
export function attackersOf(id: CardId, cards: Cards): CardId[] {
	const under = Object.values(cards).flatMap((c) =>
		c?.groupedUnder === id && ptOf(c) !== null ? [c.id] : [],
	);
	return [id, ...under];
}

/** An attack against this is an attack: a player, a ghost, a planeswalker or a battle. */
export function isAttackable(e: Endpoint, cards: Cards): boolean {
	return e.type !== "card" || /Planeswalker|Battle/.test(cards[e.id]?.origin?.info.kind ?? "");
}

/**
 * What a pile of `attacker` can be split between: the opponents still in the game (not the
 * teammates without friendly fire), the ghosts, their planeswalkers and the battles.
 */
export function pileTargets(
	m: Pick<Table, "cards" | "players" | "variants" | "general">,
	attacker: Pick<CardView, "id" | "controller">,
): Endpoint[] {
	const me = attacker.controller;
	const rival = (id: number) =>
		id !== me &&
		m.players[id] !== undefined &&
		m.players[id].eliminated === null &&
		!attacksTeammate(m.players, m.variants, me, id);
	const out: Endpoint[] = Object.values(m.players)
		.filter((j) => rival(j.id))
		.map((j) => ({ type: "player", id: j.id }));
	if (m.general?.ghost) out.push({ type: "ghost" });
	for (const i of (m.general?.extraGhosts ?? []).keys()) out.push({ type: "otherGhost", id: i });
	for (const c of Object.values(m.cards)) {
		if (!c || c.id === attacker.id || c.zone.type !== "owned" || c.zone.zone !== "battlefield")
			continue;
		const target: Endpoint = { type: "card", id: c.id };
		if (c.faceDown || !isAttackable(target, m.cards)) continue;
		// One's own battle (a Siege) is attacked too; one's own planeswalker is not.
		const battle = /Battle/.test(c.origin?.info.kind ?? "");
		if (rival(c.controller) || (battle && c.controller === me)) out.push(target);
	}
	return out;
}

/** How many go to each target: never negative, and among all of them no more than the pile has. */
export function withPart(
	parts: readonly number[],
	i: number,
	delta: number,
	size: number,
): number[] {
	const others = parts.reduce((n, x, j) => (j === i ? n : n + x), 0);
	return parts.map((x, j) => (j === i ? Math.min(Math.max(0, x + delta), size - others) : x));
}
