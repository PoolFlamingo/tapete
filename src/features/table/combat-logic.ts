import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { CombatOutcome } from "@/bindings/CombatOutcome";
import type { Endpoint } from "@/bindings/Endpoint";
import type { Fight } from "@/bindings/Fight";
import type { PlayerId } from "@/bindings/PlayerId";
import { ptOf } from "./pt";

/**
 * **Combat on the screen** (pure logic). The account of each combat is the engine's
 * (`table_engine::combat`, `general.combat`, only with the combat assistance): here only
 * what the screen decides, which combats this seat confirms or watches, the totals that the
 * defender corrects, which creatures tap when attacking and which of the creatures that
 * would die are mine.
 */

type Cards = Record<CardId, CardView | undefined>;

/** From the cards being dragged, the ones that can attack: mine, on the battlefield, with P/T. */
export function creaturesOf(ids: readonly CardId[], cards: Cards, me: PlayerId): CardId[] {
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

const strip = (s: string) => s.replace(/^~/, "").trim().toLowerCase();

/**
 * Whether a card has a trait that the screen can see by itself: its own (of the face it
 * shows), the keyword counters put by hand, what its Auras and Equipment give, the linked
 * effects and what the engine says that the cards it knows give it (`CardView.given`).
 */
export function hasTrait(c: CardView, cards: Cards, trait: string): boolean {
	const want = trait.toLowerCase();
	const own = c.faceDown ? [] : (c.origin?.info.combatTraits?.[c.face] ?? []);
	const given = Object.values(cards).flatMap((a) =>
		a?.attachedTo === c.id && !a.faceDown ? (a.origin?.info.grants ?? []) : [],
	);
	const linked = [...(c.linked ?? []), ...(c.given ?? [])].flatMap((a) => a.traits);
	// Without abilities, only what was put by hand and what the linked effects give.
	const its = c.linked?.some((a) => a.losesAbilities) ? [] : [...own, ...given];
	return [...its, ...c.keywords, ...linked].some((x) => strip(x) === want);
}

/** Of the creatures that attack, the ones the assistance taps: untapped and without vigilance. */
export function toTapOnAttack(ids: readonly CardId[], cards: Cards): CardId[] {
	return ids.filter((id) => {
		const c = cards[id];
		return c !== undefined && !c.tapped && !hasTrait(c, cards, "Vigilance");
	});
}

/** Of the creatures that attack, the ones that were already tapped (only a warning). */
export function alreadyTapped(ids: readonly CardId[], cards: Cards): CardId[] {
	return ids.filter((id) => cards[id]?.tapped === true);
}

/**
 * The combats this seat confirms, and the rest it is involved in (it attacks or blocks). In a
 * local game on one device (`anyone`) every combat is confirmed from here, as the engine allows
 * on an open table: nobody has to switch to the defender's seat.
 */
export function fightsFor(
	fights: readonly Fight[],
	me: PlayerId | null,
	cards: Cards,
	anyone = false,
): { confirm: Fight[]; watch: Fight[] } {
	const confirm: Fight[] = [];
	const watch: Fight[] = [];
	for (const f of fights) {
		if ((me !== null && f.confirmer === me) || (anyone && me !== null)) {
			confirm.push(f);
			continue;
		}
		const ids = f.attackers.flatMap((a) => [a.card, ...a.blockers]);
		const mine = me === null || ids.some((id) => cards[id]?.controller === me);
		const defendsIt = f.defender.type === "player" && f.defender.id === me;
		if (mine || defendsIt) watch.push(f);
	}
	return { confirm, watch };
}

/** Whether that creature is attacking in any of the combats. */
export function isAttacking(fights: readonly Fight[], card: CardId): boolean {
	return fights.some((f) => f.attackers.some((a) => a.card === card));
}

/** Who attacks and who blocks, so that a corrected total starts again when it changes. */
export function fightSignature(f: Fight): string {
	return f.attackers
		.map((a) => `${a.card}:${[...a.blockers].sort((x, y) => x - y).join("+")}`)
		.sort()
		.join(",");
}

/** What a defender receives, in figures: the life it loses (with the commanders'), the poison. */
export type Received = {
	life: number;
	poison: number;
	/** Of `life`, what comes from commanders (it also goes in the commander damage). */
	fromCommanders: number;
};

export function receivedBy(o: CombatOutcome, defender: Endpoint): Received {
	const h = o.hits.find((x) => sameEndpoint(x.to, defender));
	if (!h) return { life: 0, poison: 0, fromCommanders: 0 };
	const fromCommanders = h.commander.filter((c) => c.takesLife).reduce((n, c) => n + c.damage, 0);
	return { life: h.life + fromCommanders, poison: h.poison, fromCommanders };
}

export function sameEndpoint(a: Endpoint, b: Endpoint): boolean {
	if (a.type !== b.type) return false;
	if (a.type === "ghost" || b.type === "ghost") return true;
	return a.id === (b as { id: number }).id;
}

/**
 * The outcome with the totals the defender corrected: the life lost (commanders included) and
 * the poison. The commanders' damage stays (it is its own counter); the life of the rest is
 * what remains, never below 0.
 */
export function corrected(
	o: CombatOutcome,
	defender: Endpoint,
	total: { life: number; poison: number },
): CombatOutcome {
	if (defender.type === "card") return o;
	const was = receivedBy(o, defender);
	const life = Math.max(0, Math.floor(total.life) - was.fromCommanders);
	const poison = Math.max(0, Math.floor(total.poison));
	const others = o.hits.filter((h) => !sameEndpoint(h.to, defender));
	const mine = o.hits.find((h) => sameEndpoint(h.to, defender));
	if (!mine && life === 0 && poison === 0) return { ...o, hits: others };
	return {
		...o,
		hits: [...others, { to: defender, commander: mine?.commander ?? [], life, poison }],
	};
}

/**
 * Of what the last combat says would die, what I control (everyone's in a local game on one
 * device, `anyone`) and is still on the battlefield.
 */
export function myDeaths(
	deaths: readonly CardId[],
	cards: Cards,
	me: PlayerId | null,
	anyone = false,
): CardId[] {
	if (me === null) return [];
	return deaths.filter((id) => {
		const c = cards[id];
		return (
			c !== undefined &&
			(anyone || c.controller === me) &&
			c.zone.type === "owned" &&
			c.zone.zone === "battlefield"
		);
	});
}

/**
 * Of what would die, what goes whole and the piles of tokens of which only one does: a pile fights
 * with one of its own. With toughness 0 the whole pile dies.
 */
export function deathsOf(
	ids: readonly CardId[],
	cards: Cards,
): { whole: CardId[]; fromPile: CardId[] } {
	const onlyOne = (id: CardId) => {
		const c = cards[id];
		return c !== undefined && c.amount > 1 && (ptOf(c)?.r ?? 0) > 0;
	};
	return { whole: ids.filter((id) => !onlyOne(id)), fromPile: ids.filter(onlyOne) };
}
