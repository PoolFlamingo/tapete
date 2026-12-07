import type { Arrow } from "@/bindings/Arrow";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import { ptOf } from "./pt";

/**
 * **Combat in one gesture** (screen only). Dragging my creatures onto a player makes one attack
 * arrow from each (`arrow`, which already exists); the defender sees what is coming (the sum of
 * the power of the creatures pointing at them) and puts the final number. The screen only
 * suggests: nothing here decides damage.
 */
export type Attacker = { id: CardId; power: number; commander: boolean };

/** The attackers pointing at a player (a card arrow goes to the player, not to a creature). */
export function attackersAt(
	arrows: readonly Arrow[],
	cards: Record<CardId, CardView | undefined>,
	player: PlayerId,
): Attacker[] {
	const out: Attacker[] = [];
	const seen = new Set<CardId>();
	for (const f of arrows) {
		if (f.kind !== "attack" || f.to.type !== "player" || f.to.id !== player) continue;
		if (f.from.type !== "card" || seen.has(f.from.id)) continue;
		const c = cards[f.from.id];
		if (!c) continue;
		seen.add(c.id);
		out.push({
			id: c.id,
			power: Math.max(0, ptOf(c)?.f ?? 0),
			commander: c.origin?.info.isCommander === true,
		});
	}
	return out;
}

export type Damage = {
	/** All that is received once what is blocked is taken off. */
	total: number;
	/** How much of it comes from commanders (it also goes in the commander damage). */
	fromCommanders: number;
	/** What goes as plain `life` (the engine's `CommanderDamage` already takes its own off). */
	life: number;
	/** The damage of each commander, in order. */
	commanders: { id: CardId; damage: number }[];
};

/**
 * What to receive. What is blocked is taken off the creatures that are not commanders first
 * (the usual: the commander is the one you want to block least), then off the commanders'.
 * The engine's `CommanderDamage` already removes life, so `life` is only the rest.
 */
export function damageOf(attackers: readonly Attacker[], blocked: number): Damage {
	let toBlock = Math.max(0, Math.floor(blocked));
	const plain = attackers.filter((a) => !a.commander).reduce((n, a) => n + a.power, 0);
	const takenFromPlain = Math.min(plain, toBlock);
	toBlock -= takenFromPlain;
	const commanders: Damage["commanders"] = [];
	for (const a of attackers.filter((x) => x.commander)) {
		const cut = Math.min(a.power, toBlock);
		toBlock -= cut;
		if (a.power - cut > 0) commanders.push({ id: a.id, damage: a.power - cut });
	}
	const fromCommanders = commanders.reduce((n, c) => n + c.damage, 0);
	const life = plain - takenFromPlain;
	return { total: life + fromCommanders, fromCommanders, life, commanders };
}

/** A signature of who attacks, so that a panel dismissed does not come back until it changes. */
export function attackSignature(attackers: readonly Attacker[]): string {
	return attackers
		.map((a) => a.id)
		.sort((a, b) => a - b)
		.join(",");
}

/** From the cards being dragged, the ones that can attack: mine, on the battlefield, with P/T. */
export function creaturesOf(
	ids: readonly CardId[],
	cards: Record<CardId, CardView | undefined>,
	me: PlayerId,
): CardId[] {
	return ids.filter((id) => {
		const c = cards[id];
		return (
			c !== undefined &&
			c.controller === me &&
			c.zone.type === "owned" &&
			c.zone.zone === "battlefield" &&
			ptOf(c) !== null
		);
	});
}
