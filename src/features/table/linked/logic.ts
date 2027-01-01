import type { AppliedEffect } from "@/bindings/AppliedEffect";
import type { CardFilter } from "@/bindings/CardFilter";
import type { CardId } from "@/bindings/CardId";
import type { CardInfo } from "@/bindings/CardInfo";
import type { CardView } from "@/bindings/CardView";
import type { EffectOffer } from "@/bindings/EffectOffer";
import type { Gives } from "@/bindings/Gives";
import type { Hold } from "@/bindings/Hold";
import type { Lasts } from "@/bindings/Lasts";
import type { LinkedView } from "@/bindings/LinkedView";
import type { NewEffect } from "@/bindings/NewEffect";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Targets } from "@/bindings/Targets";

/**
 * **Linked effects on the screen** (pure logic): what a card gives to others while it is there
 * (`table_engine::linked`). The engine decides whom each effect reaches and what it adds, and
 * sends it already counted on each card (`CardView.linked`); here, only how it is asked for,
 * which offers of a card are still to be made, and what is painted together.
 */

type Cards = Record<CardId, CardView | undefined>;

export const NO_FILTER: CardFilter = {
	whose: "mine",
	other: false,
	types: [],
	anyType: [],
	notTypes: [],
	color: null,
	keyword: null,
	token: null,
	tapped: null,
	legendary: false,
	commander: false,
	attacking: false,
	withCounter: false,
	modified: false,
	minPower: null,
	maxPower: null,
	minToughness: null,
	maxToughness: null,
	powerOrToughness: false,
};

export const asksPower = (f: CardFilter) => f.minPower !== null || f.maxPower !== null;
/** Earlier effects do not say anything of the toughness. */
export const asksToughness = (f: CardFilter) => f.minToughness != null || f.maxToughness != null;

export const NOTHING: Gives = {
	power: null,
	toughness: null,
	base: null,
	traits: [],
	counters: {},
	losesAbilities: false,
	noUntap: false,
	playerEffects: [],
	players: "mine",
};

export const fixed = (n: number) => ({ type: "fixed", n }) as const;

/** Whether an effect says nothing (the engine refuses it). */
export function givesNothing(g: Gives): boolean {
	return (
		g.power === null &&
		g.toughness === null &&
		g.base === null &&
		g.traits.length === 0 &&
		Object.keys(g.counters).length === 0 &&
		!g.losesAbilities &&
		!g.noUntap &&
		g.playerEffects.length === 0
	);
}

/** The same filter, whoever wrote it: what is not asked for may be missing. */
export const sameFilter = (a: CardFilter, b: CardFilter) =>
	JSON.stringify({ ...NO_FILTER, ...a }) === JSON.stringify({ ...NO_FILTER, ...b });

/**
 * Asks for the power or the toughness between two numbers. The first time both are asked for,
 * one of the two is enough, as the cards say it («with power or toughness 1 or less»).
 */
export function withRange(
	f: CardFilter,
	what: "power" | "toughness",
	min: number | null,
	max: number | null,
): CardFilter {
	const next =
		what === "power"
			? { ...f, minPower: min, maxPower: max }
			: { ...f, minToughness: min, maxToughness: max };
	const had = asksPower(f) && asksToughness(f);
	const both = asksPower(next) && asksToughness(next);
	return { ...next, powerOrToughness: both && (!had || f.powerOrToughness === true) };
}

const PT_KIND = /^([+-]\d+)\/([+-]\d+)$/;

/**
 * What `n` counters of a kind give when they are linked: a `+X/+Y` is power and toughness, the
 * rest a counter with its name. (They are not real counters: proliferating does not touch them.)
 */
export function givesOfCounter(kind: string, n: number): Gives {
	const m = PT_KIND.exec(kind);
	if (m) return { ...NOTHING, power: fixed(Number(m[1]) * n), toughness: fixed(Number(m[2]) * n) };
	return { ...NOTHING, counters: { [kind]: n } };
}

/** What the linked effects of a card add up to, for its badges and its power and toughness. */
export type LinkedSum = {
	power: number;
	toughness: number;
	base: [number, number] | null;
	traits: { kind: string; temporary: boolean }[];
	counters: { kind: string; n: number; temporary: boolean }[];
	losesAbilities: boolean;
	noUntap: boolean;
	/** All of what changes its power and toughness is only for a while. */
	temporary: boolean;
};

const NO_SUM: LinkedSum = {
	power: 0,
	toughness: 0,
	base: null,
	traits: [],
	counters: [],
	losesAbilities: false,
	noUntap: false,
	temporary: false,
};

export function linkedSum(linked: readonly AppliedEffect[] | undefined): LinkedSum {
	if (!linked || linked.length === 0) return NO_SUM;
	const traits = new Map<string, boolean>();
	const counters = new Map<string, { n: number; temporary: boolean }>();
	const s: LinkedSum = { ...NO_SUM, temporary: true };
	let changes = false;
	for (const a of linked) {
		s.power += a.power;
		s.toughness += a.toughness;
		// The last one made wins, as in the engine (`Applied::base`).
		if (a.base) s.base = a.base;
		if (a.power !== 0 || a.toughness !== 0) {
			changes = true;
			s.temporary = s.temporary && a.temporary;
		}
		for (const k of a.traits) traits.set(k, (traits.get(k) ?? true) && a.temporary);
		for (const [k, n] of Object.entries(a.counters)) {
			const had = counters.get(k);
			counters.set(k, {
				n: (had?.n ?? 0) + (n ?? 0),
				temporary: (had?.temporary ?? true) && a.temporary,
			});
		}
		s.losesAbilities ||= a.losesAbilities;
		s.noUntap ||= a.noUntap;
	}
	s.temporary = s.temporary && changes;
	s.traits = [...traits].map(([kind, temporary]) => ({ kind, temporary }));
	s.counters = [...counters].map(([kind, c]) => ({ kind, ...c }));
	return s;
}

/** The cards an effect reaches now (what the engine says of each card). */
export function reachedBy(cards: Cards, effect: number): CardId[] {
	return Object.values(cards).flatMap((c) =>
		c?.linked?.some((a) => a.effect === effect) ? [c.id] : [],
	);
}

/**
 * The offers of a card's text. A game saved before 4.3 does not bring them: from it, only the
 * fixed bonus of an Aura or Equipment.
 */
export function offersOf(info: CardInfo | undefined): EffectOffer[] {
	if (!info) return [];
	if (info.offers) return info.offers;
	if (!info.flatBonus) return [];
	const [p, r] = info.flatBonus;
	return [
		{
			text: `+${p}/+${r}`,
			face: 0,
			when: "enters",
			does: {
				type: "effect",
				gives: { ...NOTHING, power: fixed(p), toughness: fixed(r) },
				to: { type: "attachedTo" },
				lasts: { type: "whileSource" },
				condition: null,
				snapshot: false,
			},
			chooseType: false,
		},
	];
}

/** An offer with its place in the card's list (what `NewEffect.offer` says). */
export type Numbered = { i: number; offer: EffectOffer };

/**
 * What Soulbond gives to both: it comes with the pair and goes away with it (`linked/pairs.ts`),
 * so it is never offered on its own.
 */
const isOfThePair = (o: EffectOffer) => o.does.type === "effect" && o.does.to.type === "pair";

/** The offers of the face the card shows; none face down. */
export function visibleOffers(c: CardView): Numbered[] {
	if (c.faceDown) return [];
	return offersOf(c.origin?.info)
		.map((offer, i) => ({ i, offer }))
		.filter((x) => x.offer.face === c.face && !isOfThePair(x.offer));
}

/** Whether an offer of this card is already linked (a one-off can be applied again). */
export function isApplied(
	linked: readonly LinkedView[],
	holds: readonly Hold[],
	card: CardId,
	x: Numbered,
): boolean {
	// Done as many times as the card says: nothing stays linked.
	if (x.offer.does.type === "empower") return false;
	if (x.offer.does.type === "hold") {
		return x.offer.when === "enters" && holds.some((h) => h.source === card && !h.released);
	}
	return linked.some(
		(l) =>
			l.effect.source === card && l.effect.offer === x.i && l.effect.lasts.type === "whileSource",
	);
}

/** It is for what the card is attached to (an Aura, an Equipment): it is offered on attaching. */
export function isForAttached(x: Numbered, info: CardInfo | undefined): boolean {
	const d = x.offer.does;
	if (d.type === "effect") return d.to.type === "attachedTo";
	return d.type === "hold" && d.kind === "control" && /\bAura\b/.test(info?.kind ?? "");
}

/**
 * What the combat assistance already counts by itself and only that: the keywords an Aura or
 * Equipment gives (`CardInfo.grants`) and the cards of its catalogue (`combatEffect`).
 */
function alreadyCounted(x: Numbered, info: CardInfo | undefined, combat: boolean): boolean {
	const d = x.offer.does;
	if (!combat || d.type !== "effect") return false;
	const onlyTraits = givesNothing({ ...d.gives, traits: [] });
	return onlyTraits && (d.to.type === "attachedTo" || info?.combatEffect != null);
}

type Moment = "enters" | "attached" | "spell";

/** The offers to make by themselves at a moment (the rest wait in the card's menu). */
export function offersAt(
	c: CardView,
	moment: Moment,
	linked: readonly LinkedView[],
	holds: readonly Hold[],
	combat: boolean,
): Numbered[] {
	const info = c.origin?.info;
	return visibleOffers(c).filter((x) => {
		if (isApplied(linked, holds, c.id, x) || alreadyCounted(x, info, combat)) return false;
		if (moment === "spell") return x.offer.when === "spell";
		return x.offer.when === "enters" && isForAttached(x, info) === (moment === "attached");
	});
}

/** «Until your next turn» is of whoever applies it. */
export function lastsFor(lasts: Lasts, me: PlayerId): Lasts {
	return lasts.type === "untilTurnOf" ? { type: "untilTurnOf", player: me } : lasts;
}

/** The effect of an offer, ready to ask for. `type`: the creature type chosen, if it asks. */
export function effectOf(
	x: Numbered,
	source: CardId | null,
	me: PlayerId,
	type: string | null,
): NewEffect | null {
	const d = x.offer.does;
	if (d.type !== "effect") return null;
	let to: Targets = d.to;
	if (type !== null && to.type === "group") {
		to = { ...to, filter: { ...to.filter, types: [...to.filter.types, type] } };
	}
	return {
		source,
		gives: d.gives,
		to,
		lasts: lastsFor(d.lasts, me),
		condition: d.condition,
		offer: x.i,
		snapshot: d.snapshot,
	};
}

/**
 * The abilities a card has from others, to paint them once each: those of the linked effects and
 * those that the combat assistance counts by itself (`CardView.given`), without the ones already
 * painted because they were put by hand.
 */
export function traitsFromOthers(c: CardView, linked: LinkedSum["traits"]): LinkedSum["traits"] {
	const given = (c.given ?? []).flatMap((g) => g.traits);
	const own = c.faceDown ? [] : (c.origin?.info.combatTraits?.[c.face] ?? []);
	const seen = new Set([...linked.map((x) => x.kind), ...own]);
	const more = [...new Set(given)].filter((kind) => !seen.has(kind));
	return [...linked, ...more.map((kind) => ({ kind, temporary: false }))].filter(
		(x) => !c.keywords.includes(x.kind),
	);
}

/** What the table counts of a card without anybody linking it: to whom it gives what. */
export type Automatic = { source: CardId; traits: string[]; cards: CardId[] };

export function automatic(cards: Cards): Automatic[] {
	const out = new Map<CardId, Automatic>();
	for (const c of Object.values(cards)) {
		for (const g of c?.given ?? []) {
			const had = out.get(g.source) ?? { source: g.source, traits: g.traits, cards: [] };
			out.set(g.source, { ...had, cards: [...had.cards, (c as CardView).id] });
		}
	}
	return [...out.values()].sort((a, b) => a.source - b.source);
}

/** Whether the combat assistance knows the card and counts what it says by itself. */
export const countedByItself = (c: CardView | undefined, combat: boolean): boolean =>
	combat && c !== undefined && !c.faceDown && c.origin?.info.combatEffect != null;

/** The durations that end when the source goes: only for something that is on the battlefield. */
export const needsSource = (l: Lasts) =>
	l.type === "whileSource" || l.type === "whileSourceTapped" || l.type === "whileControlled";

export const isOnBattlefield = (c: CardView | undefined): boolean =>
	c?.zone.type === "owned" && c.zone.zone === "battlefield";

/** The subtypes on the battlefield and in a player's sight, the most repeated first. */
export function subtypesInPlay(cards: Cards, me: PlayerId | null): string[] {
	const n = new Map<string, number>();
	for (const c of Object.values(cards)) {
		const info = c?.origin?.info;
		if (!c || !info?.isCreature || c.faceDown || (me !== null && c.controller !== me)) continue;
		const front = (info.kind ?? "").split(" // ")[c.face] ?? info.kind ?? "";
		for (const s of (front.split("—")[1] ?? "").trim().split(/\s+/)) {
			if (s) n.set(s, (n.get(s) ?? 0) + 1);
		}
	}
	return [...n].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([s]) => s);
}
