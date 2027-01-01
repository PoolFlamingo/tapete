import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { EffectOffer } from "@/bindings/EffectOffer";
import type { LoyaltyAbility } from "@/bindings/LoyaltyAbility";
import type { LoyaltyStep } from "@/bindings/LoyaltyStep";
import type { PlayerId } from "@/bindings/PlayerId";
import type { TokenSpec } from "@/bindings/TokenSpec";
import type { Table } from "@/stores/table-store";
import { isOnBattlefield } from "../linked/logic";
import { givesText, offerText, targetsText, typeName } from "../linked/names";

type T = (source: string, vars?: Record<string, string | number>) => string;
type Cards = Table["cards"];

/**
 * **The loyalty abilities of a planeswalker** (pure logic). What each one does is read by Rust from
 * the text (`table/loyalty_text.rs`); the engine changes the loyalty and does it as one event
 * (`table_engine::loyalty`). Here, which ones a card has now and what they say.
 */

export const LOYALTY = "loyalty";

/** The type line of the token of «empower Jace». */
const JACE = "Token Planeswalker — Jace";

/** Whether it is a planeswalker, or anything with loyalty counters on it. */
export function hasLoyalty(c: CardView | undefined): boolean {
	if (!c || c.faceDown || !isOnBattlefield(c)) return false;
	if (c.counters[LOYALTY] !== undefined) return true;
	const kinds = (c.origin?.info.kind ?? "").split(" // ");
	return (kinds[c.face] ?? kinds[0] ?? "").includes("Planeswalker");
}

export const loyaltyOf = (c: CardView): number => c.counters[LOYALTY] ?? 0;

/** An ability it can use, and the card that says it (itself or the one that gives it). */
export type Usable = { ability: LoyaltyAbility; from: CardView };

/** Its own abilities and those that cards of its controller give to every planeswalker. */
export function abilitiesOf(c: CardView, cards: Cards): Usable[] {
	if (!hasLoyalty(c)) return [];
	const own = (c.origin?.info.loyaltyText?.own ?? [])
		.filter((a) => a.face === c.face)
		.map((ability) => ({ ability, from: c }));
	const given = Object.values(cards).flatMap((x) => {
		if (!x || x.controller !== c.controller || x.faceDown || x.phasedOut || !isOnBattlefield(x))
			return [];
		return (x.origin?.info.loyaltyText?.given ?? [])
			.filter((a) => a.face === x.face)
			.map((ability) => ({ ability, from: x }));
	});
	return [...own, ...given];
}

/** Why it uses no ability now, unless the player insists: it already has, or it is not their turn. */
export function waits(c: CardView, active: PlayerId | null): "used" | "turn" | null {
	if (c.loyaltyUsed) return "used";
	return active !== null && active !== c.controller ? "turn" : null;
}

/** Whether it has enough loyalty for the cost (that of −X is asked). */
export const canPay = (c: CardView, cost: number | null): boolean =>
	cost === null ? loyaltyOf(c) > 0 : loyaltyOf(c) + cost >= 0;

/** «+2», «−3», «0», «−X», as the cards write it. */
export function costText(cost: number | null): string {
	if (cost === null) return "−X";
	return cost > 0 ? `+${cost}` : cost < 0 ? `−${-cost}` : "0";
}

function tokenText(token: Pick<TokenSpec, "name" | "kind" | "power" | "toughness">, t: T): string {
	if (token.kind.startsWith("Emblem")) return t("Emblem");
	const types = (token.kind.split(" — ")[1] ?? "").split(" ").filter(Boolean);
	// One with a name of its own («Voja») keeps it.
	const name =
		types.length > 0 && types.join(" ") === token.name
			? types.map((x) => typeName(x, t)).join(" ")
			: token.name;
	return token.power === null ? name : `${name} ${token.power}/${token.toughness}`;
}

const many = (n: number | "X", what: string) => (n === 1 ? what : `${n} × ${what}`);

/** What a step does, in few words. `offers`: those of the card that says it. */
export function stepText(s: LoyaltyStep, offers: readonly EffectOffer[], t: T): string {
	switch (s.type) {
		case "extraTurn":
			return t("An extra turn");
		case "offer": {
			const o = offers[s.offer];
			return o ? offerText(o, t) : "";
		}
	}
	const n = s.n ?? "X";
	switch (s.type) {
		case "token":
			return many(n, tokenText(s.token, t));
		case "draw":
			return t("Draw {n} cards", { n });
		case "mill":
			return t("Mill {n} cards", { n });
		case "gainLife":
			return t("Gain {n} life", { n });
		case "loseLife":
			return t("Lose {n} life", { n });
		case "opponentsLose":
			return t("{name} loses {n} life", { name: t("Each opponent"), n });
		case "countersOnMine":
			return t("{what} on each own creature", { what: many(n, "+1/+1") });
		case "scry":
			return t("Scry {n}", { n });
		case "surveil":
			return t("Surveil {n}", { n });
		case "empower":
			return t("Empower Jace {n}", { n });
	}
}

/** What an ability has done, from its event: the same words as in the menu. */
export function doneText(a: Action, cards: Cards, t: T): string {
	switch (a.type) {
		case "createToken": {
			const { from } = a;
			if (from.type !== "card") return many(a.amount, t("Token##card"));
			const { name, info } = from.origin;
			// The only token with loyalty that an ability creates.
			if (info.kind === JACE) return t("Empower Jace {n}", { n: Number(info.loyalty ?? 0) });
			return many(
				a.amount,
				tokenText({ name, kind: info.kind ?? "", power: info.power, toughness: info.toughness }, t),
			);
		}
		case "draw":
			return t("Draw {n} cards", { n: a.n });
		case "mill":
			return t("Mill {n} cards", { n: a.n });
		case "life":
			return a.delta < 0 ? t("Lose {n} life", { n: -a.delta }) : t("Gain {n} life", { n: a.delta });
		case "lifeToAll":
			return t("{name} loses {n} life", { name: t("Each opponent"), n: -a.delta });
		case "counter":
			if (a.kind === LOYALTY) return t("Empower Jace {n}", { n: a.delta });
			return t("{what} on each own creature", { what: many(a.delta, a.kind) });
		case "extraTurn":
			return t("An extra turn");
		case "link":
			return `${givesText(a.effect.gives, t)} → ${targetsText(a.effect.to, cards, t)}`;
		default:
			return "";
	}
}

/** The cards of a list whose loyalty can change by `delta`. */
export const loyaltyTargets = (ids: readonly CardId[], cards: Cards, delta: number): CardId[] =>
	ids.filter((id) => {
		const c = cards[id];
		return c !== undefined && hasLoyalty(c) && loyaltyOf(c) + delta >= 0;
	});
