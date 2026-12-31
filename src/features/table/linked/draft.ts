import type { Amount } from "@/bindings/Amount";
import type { CardFilter } from "@/bindings/CardFilter";
import type { CardId } from "@/bindings/CardId";
import type { Condition } from "@/bindings/Condition";
import type { Count } from "@/bindings/Count";
import type { EffectOffer } from "@/bindings/EffectOffer";
import type { Gives } from "@/bindings/Gives";
import type { HoldKind } from "@/bindings/HoldKind";
import type { Lasts } from "@/bindings/Lasts";
import type { NewEffect } from "@/bindings/NewEffect";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Targets } from "@/bindings/Targets";
import { DIVING } from "../diving";
import { fixed, givesNothing, NO_FILTER, NOTHING } from "./logic";

/**
 * **An effect being written by hand** (pure logic of `effect-dialog.tsx`). 🛑 It is kept in the
 * engine's own types, so whatever the table can read from a card's text can be opened here,
 * changed and applied: there is nothing the texts do that cannot be done by hand
 * (`draftOf` and `effectOfDraft` are each other's inverse, `linked-draft.test.ts`).
 */
export type Draft = {
	/** To cards, to players, or holding cards (exiled or taken) while it lasts. */
	does: "cards" | "players" | HoldKind;
	gives: Gives;
	to: "group" | "source" | "attachedTo" | "pair" | "chosen";
	filter: CardFilter;
	lasts: Lasts["type"];
	condition: Condition | null;
	/** Of a group, only the ones there now. */
	snapshot: boolean;
};

export function newDraft(attached: boolean): Draft {
	return {
		does: "cards",
		gives: NOTHING,
		to: attached ? "attachedTo" : "group",
		filter: { ...NO_FILTER, other: true, types: ["Creature"] },
		lasts: "whileSource",
		condition: null,
		snapshot: false,
	};
}

/** What a card's text does, as if it had been written by hand. */
export function draftOf(offer: EffectOffer): Draft {
	const d = offer.does;
	const base = { ...newDraft(false), lasts: d.lasts.type };
	if (d.type === "hold") return { ...base, does: d.kind };
	if (d.type === "chosen") return { ...base, gives: d.gives, to: "chosen" };
	const rest = { ...base, gives: d.gives, condition: d.condition, snapshot: d.snapshot };
	switch (d.to.type) {
		case "group":
			return { ...rest, to: "group", filter: d.to.filter };
		case "nobody":
			return { ...rest, does: "players" };
		case "cards":
			return { ...rest, to: "chosen" };
		default:
			return { ...rest, to: d.to.type };
	}
}

const looksAtPower = (f: CardFilter) => f.minPower !== null || f.maxPower !== null;
const changesPt = (g: Gives) => g.power !== null || g.toughness !== null || g.base !== null;

/**
 * Whether the group has to be the one there is now: what ends card by card (its combat damage,
 * its next untap) and changing the power of those chosen by their power.
 */
export function onlyNow(d: Draft): boolean {
	return (
		d.does === "cards" &&
		d.to === "group" &&
		(d.lasts === "combatDamage" ||
			d.lasts === "nextUntap" ||
			(looksAtPower(d.filter) && changesPt(d.gives)))
	);
}

/** The durations that make sense for what it does. */
export function durationsFor(d: Draft, sourceTapped: boolean): Lasts["type"][] {
	return [
		"whileSource",
		...(sourceTapped ? (["whileSourceTapped"] as const) : []),
		"whileControlled",
		"endOfTurn",
		"untilTurnOf",
		...(d.does === "cards" ? (["combatDamage", "nextUntap"] as const) : []),
		"manual",
	];
}

export const lastsOf = (type: Lasts["type"], me: PlayerId): Lasts =>
	type === "untilTurnOf" ? { type, player: me } : { type };

/** What it gives, without what is left over from another kind of effect. */
export function givesOf(d: Draft): Gives {
	return d.does === "players"
		? { ...NOTHING, playerEffects: d.gives.playerEffects, players: d.gives.players }
		: { ...d.gives, playerEffects: [], players: "mine" };
}

/** Whether something is still missing to apply it. */
export function isIncomplete(d: Draft): boolean {
	if (d.does === "exile" || d.does === "control") return false;
	const c = d.condition;
	return givesNothing(givesOf(d)) || (c?.type === "sourceCounters" && c.kind.trim() === "");
}

/**
 * The effect, ready to ask for; `null` if it needs cards that are chosen on the table. The one
 * that lasts until the next untap says its cards by name: only a list knows who has skipped it.
 */
export function effectOfDraft(
	d: Draft,
	source: CardId,
	attachedTo: CardId | null,
	me: PlayerId,
): NewEffect | null {
	if (d.does === "exile" || d.does === "control") return null;
	if (d.does === "cards" && d.to === "chosen") return null;
	let to: Targets;
	if (d.does === "players") to = { type: "nobody" };
	else if (d.to === "group") to = { type: "group", filter: d.filter, except: [] };
	else if (d.to === "pair" && d.lasts !== "nextUntap") to = { type: "pair" };
	else {
		const card = d.to === "source" ? source : attachedTo;
		if (d.lasts === "nextUntap") {
			if (card === null) return null;
			to = { type: "cards", cards: [card] };
		} else to = { type: d.to === "source" ? "source" : "attachedTo" };
	}
	return {
		source,
		gives: givesOf(d),
		to,
		lasts: lastsOf(d.lasts, me),
		condition: d.condition,
		offer: null,
		snapshot: to.type === "group" && (d.snapshot || onlyNow(d)),
	};
}

/** Power and toughness as they are written: a number each and, if it is so, for each what. */
export type Pt = {
	/** They become this instead of being added. */
	base: boolean;
	each: [number, number];
	/** What is counted; `null`: only once. */
	per: Count | null;
	/** What is added once besides what is counted (`1+*`). */
	plus: [number, number];
};

export function ptOfGives(g: Gives): Pt {
	const both: [Amount | null, Amount | null] = g.base ?? [g.power, g.toughness];
	const per = both.find((a) => a?.type === "per");
	const count = per?.type === "per" ? per.count : null;
	const each = (a: Amount | null) => (a === null ? 0 : a.type === "per" ? a.each : count ? 0 : a.n);
	const plus = (a: Amount | null) => (a === null ? 0 : a.type === "per" ? a.plus : count ? a.n : 0);
	return {
		base: g.base !== null,
		each: [each(both[0]), each(both[1])],
		per: count,
		plus: [plus(both[0]), plus(both[1])],
	};
}

export function withPt(g: Gives, pt: Pt): Gives {
	const amount = (i: 0 | 1): Amount =>
		pt.per && pt.each[i] !== 0
			? { type: "per", each: pt.each[i], count: pt.per, plus: pt.plus[i] }
			: fixed(pt.per ? pt.plus[i] : pt.each[i]);
	const [p, r] = [amount(0), amount(1)];
	if (pt.base) return { ...g, power: null, toughness: null, base: [p, r] };
	const isZero = (a: Amount) => a.type === "fixed" && a.n === 0;
	const none = isZero(p) && isZero(r);
	return { ...g, power: none ? null : p, toughness: none ? null : r, base: null };
}

/** The filter written with everything it can ask for, off. */
export type FilterFlag =
	| "other"
	| "legendary"
	| "commander"
	| "attacking"
	| "withCounter"
	| "modified";

export type TypeRule = "types" | "anyType" | "notTypes";

/** Puts a type in one of the three lists (it is only in one), or takes it out. */
export function withType(f: CardFilter, type: string, rule: TypeRule | null): CardFilter {
	const out = {
		...f,
		types: f.types.filter((x) => x !== type),
		anyType: f.anyType.filter((x) => x !== type),
		notTypes: f.notTypes.filter((x) => x !== type),
	};
	return rule === null ? out : { ...out, [rule]: [...out[rule], type] };
}

/**
 * Adds a keyword or takes it out. Diving is a state that ends when it deals its combat damage: a
 * new effect that only gives that changes to last until then.
 */
export function withTrait(d: Draft, kind: string, on: boolean): Draft {
	const traits = d.gives.traits.filter((x) => x !== kind);
	const gives = { ...d.gives, traits: on ? [...traits, kind] : traits };
	const next = { ...d, gives };
	return on && kind === DIVING && d.lasts === "whileSource"
		? { ...next, lasts: "combatDamage" }
		: next;
}
