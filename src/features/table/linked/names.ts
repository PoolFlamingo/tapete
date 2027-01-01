import { create } from "zustand";
import type { Amount } from "@/bindings/Amount";
import type { AppliedEffect } from "@/bindings/AppliedEffect";
import type { CardFilter } from "@/bindings/CardFilter";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Condition } from "@/bindings/Condition";
import type { EffectOffer } from "@/bindings/EffectOffer";
import type { Gives } from "@/bindings/Gives";
import type { Lasts } from "@/bindings/Lasts";
import type { Targets } from "@/bindings/Targets";
import type { Whose } from "@/bindings/Whose";
import { markForTranslation } from "@/components/language-provider";
import { call } from "@/lib/ipc";
import type { Lang } from "@/lib/languages";
import { effectName } from "../combat-names";
import { counterName } from "../counters";
import { asksPower, asksToughness } from "./logic";

type T = (source: string, vars?: Record<string, string | number>) => string;

/**
 * **What a linked effect says, in words**: short pieces joined with « · », not sentences, so
 * that they read well in the 15 languages («+1/+1 · Flying», «Mine · Elf · others»).
 */

/** The names of the subtypes in the interface language (`table_subtypes`), read once per language. */
export const useSubtypes = create<{ lang: string | null; names: Map<string, string> }>(() => ({
	lang: null,
	names: new Map(),
}));

export async function loadSubtypes(lang: Lang) {
	if (useSubtypes.getState().lang === lang) return;
	useSubtypes.setState({ lang });
	try {
		const all = await call("table_subtypes", { lang });
		if (useSubtypes.getState().lang !== lang) return;
		useSubtypes.setState({ names: new Map(all.map(([en, name]) => [en, name ?? en])) });
	} catch {
		// Without them they are written in English.
		useSubtypes.setState({ lang: null });
	}
}

export const CARD_TYPES: { kind: string; name: string }[] = [
	{ kind: "Creature", name: markForTranslation("Creatures") },
	{ kind: "Artifact", name: markForTranslation("Artifacts") },
	{ kind: "Enchantment", name: markForTranslation("Enchantments") },
	{ kind: "Land", name: markForTranslation("Lands") },
	{ kind: "Planeswalker", name: markForTranslation("Planeswalkers") },
	{ kind: "Battle", name: markForTranslation("Battles") },
];

export function typeName(kind: string, t: T): string {
	const card = CARD_TYPES.find((x) => x.kind === kind);
	if (card) return t(card.name);
	// Some translations come in lower case («kor»), and here each one is a name on its own.
	const name = useSubtypes.getState().names.get(kind) ?? kind;
	return name.charAt(0).toLocaleUpperCase() + name.slice(1);
}

export const COLOR_NAMES: { kind: string; name: string }[] = [
	{ kind: "W", name: markForTranslation("White") },
	{ kind: "U", name: markForTranslation("Blue") },
	{ kind: "B", name: markForTranslation("Black") },
	{ kind: "R", name: markForTranslation("Red") },
	{ kind: "G", name: markForTranslation("Green") },
	{ kind: "C", name: markForTranslation("Colorless") },
];

export const WHOSE_NAMES: Record<Whose, string> = {
	mine: markForTranslation("Mine##cards"),
	opponents: markForTranslation("My opponents'"),
	all: markForTranslation("Everyone's"),
};

/** The same with «other»: everything but the source. */
const OTHERS_NAMES: Record<Whose, string> = {
	mine: markForTranslation("My others##cards"),
	opponents: markForTranslation("My opponents'"),
	all: markForTranslation("All the others##cards"),
};

/** «power 2 or more», «power or toughness 1 or less» as the cards say it. */
function ptTexts(f: CardFilter, t: T): string[] {
	const power = [
		f.minPower !== null ? t("power {n} or more", { n: f.minPower }) : "",
		f.maxPower !== null ? t("power {n} or less", { n: f.maxPower }) : "",
	].filter(Boolean);
	const toughness = [
		f.minToughness != null ? t("toughness {n} or more", { n: f.minToughness }) : "",
		f.maxToughness != null ? t("toughness {n} or less", { n: f.maxToughness }) : "",
	].filter(Boolean);
	if (!f.powerOrToughness || !asksPower(f) || !asksToughness(f)) return [...power, ...toughness];
	const same = f.minPower === (f.minToughness ?? null) && f.maxPower === (f.maxToughness ?? null);
	if (same && f.minPower === null)
		return [t("power or toughness {n} or less", { n: f.maxPower ?? 0 })];
	if (same && f.maxPower === null)
		return [t("power or toughness {n} or more", { n: f.minPower ?? 0 })];
	return [t("{one} or {other}", { one: power.join(" · "), other: toughness.join(" · ") })];
}

export function filterText(f: CardFilter, t: T): string {
	// «Creature» goes without saying next to a creature type.
	const sub = [...f.types, ...f.anyType].some((x) => !CARD_TYPES.some((c) => c.kind === x));
	const types = f.types.filter((x) => !(sub && x === "Creature")).map((x) => typeName(x, t));
	const color = COLOR_NAMES.find((c) => c.kind === f.color);
	return [
		t((f.other ? OTHERS_NAMES : WHOSE_NAMES)[f.whose]),
		...types,
		f.anyType.map((x) => typeName(x, t)).join(" / "),
		...f.notTypes.map((x) => t("not {type}", { type: typeName(x, t) })),
		color ? t(color.name) : "",
		f.keyword ? t("already with «{ability}»", { ability: counterName(f.keyword, t) }) : "",
		f.token === true ? t("tokens") : f.token === false ? t("not tokens") : "",
		f.tapped === true ? t("tapped") : f.tapped === false ? t("untapped") : "",
		f.legendary ? t("legendary") : "",
		f.commander ? t("commanders") : "",
		f.attacking ? t("attacking") : "",
		f.withCounter ? t("with a counter") : "",
		f.modified ? t("modified") : "",
		...ptTexts(f, t),
	]
		.filter(Boolean)
		.join(" · ");
}

const signed = (n: number) => (n >= 0 ? `+${n}` : `${n}`);

/** What is counted («artifacts of mine», «cards in my hand»…). */
function countText(a: Extract<Amount, { type: "per" }>, t: T): string {
	switch (a.count.type) {
		case "hand":
			return `${t("cards in hand")} (${t(WHOSE_NAMES[a.count.whose])})`;
		case "counters":
			return t("{kind} counters on it", { kind: counterName(a.count.kind, t) });
		case "cards": {
			const what = filterText(a.count.filter, t);
			if (a.count.zone === "graveyard") return `${t("Graveyard")}: ${what}`;
			if (a.count.zone === "exile") return `${t("Exile")}: ${what}`;
			return what;
		}
	}
}

/** The number with its sign, or what it is multiplied by. */
function amountText(a: Amount | null): string {
	if (a === null) return "+0";
	if (a.type === "fixed") return signed(a.n);
	return a.plus === 0 ? signed(a.each) : `${a.plus}${signed(a.each)}`;
}

export function givesText(g: Gives, t: T): string {
	const parts: string[] = [];
	if (g.base) {
		const n = (a: Amount) => (a.type === "fixed" ? String(a.n) : "X");
		parts.push(t("Base {power}/{toughness}", { power: n(g.base[0]), toughness: n(g.base[1]) }));
		const x = g.base.find((a) => a.type === "per");
		if (x?.type === "per") parts.push(`X = ${countText(x, t)}`);
	}
	if (g.power || g.toughness) {
		const x = [g.power, g.toughness].find((a) => a?.type === "per");
		const pt = `${amountText(g.power)}/${amountText(g.toughness)}`;
		parts.push(x?.type === "per" ? `${pt} × (${countText(x, t)})` : pt);
	}
	parts.push(...g.traits.map((k) => counterName(k, t)));
	for (const [k, n] of Object.entries(g.counters)) {
		parts.push(`${counterName(k, t)}${n !== 1 ? ` ×${n}` : ""}`);
	}
	if (g.losesAbilities) parts.push(t("Loses its abilities"));
	if (g.noUntap) parts.push(t("Doesn't untap"));
	parts.push(...g.playerEffects.map((e) => effectName(e, t)));
	return parts.join(" · ");
}

export const LASTS_NAMES: Record<Lasts["type"], string> = {
	whileSource: markForTranslation("While the card is there"),
	whileSourceTapped: markForTranslation("While the card stays tapped"),
	whileControlled: markForTranslation("While I control the card"),
	endOfTurn: markForTranslation("Until end of turn"),
	untilTurnOf: markForTranslation("Until my next turn"),
	nextUntap: markForTranslation("During its next untap"),
	combatDamage: markForTranslation("Until it deals combat damage"),
	manual: markForTranslation("Until I remove it"),
};

export function conditionText(c: Condition, t: T): string {
	switch (c.type) {
		case "sourceTapped":
			return t("while it is tapped");
		case "sourceUntapped":
			return t("while it is untapped");
		case "myTurn":
			return t("on my turn");
		case "blessing":
			return t("with the city's blessing");
		case "monarch":
			return t("while I'm the monarch");
		case "commanderInPlay":
			return t("with my commander on the battlefield");
		case "atLeast":
			return t("with {n} or more: {what}", { n: c.n, what: filterText(c.filter, t) });
		case "sourceCounters":
			return t("with {n} or more {kind} counters", { n: c.n, kind: counterName(c.kind, t) });
	}
}

export function targetsText(to: Targets, cards: Record<CardId, CardView | undefined>, t: T) {
	switch (to.type) {
		case "cards":
			return to.cards.length > 3
				? t("{n} cards", { n: to.cards.length })
				: to.cards.map((id) => cards[id]?.origin?.name ?? t("a card")).join(", ");
		case "group":
			return filterText(to.filter, t);
		case "attachedTo":
			return t("What it is attached to");
		case "source":
			return t("Itself");
		case "pair":
			return t("The pair");
		case "nobody":
			return t("Players");
	}
}

/** The kinds of table rule that nobody applies but the players (`CardInfo.tableRules`). */
export const TABLE_RULES: Record<string, { name: string; icon: string }> = {
	cost: { name: markForTranslation("Changes what things cost"), icon: "game-icons:two-coins" },
	forbids: { name: markForTranslation("Forbids or limits something"), icon: "lucide:ban" },
	landDrop: { name: markForTranslation("Additional lands"), icon: "game-icons:island" },
	handSize: { name: markForTranslation("Changes the hand size"), icon: "lucide:hand" },
	entersTapped: { name: markForTranslation("Things enter tapped"), icon: "lucide:rotate-cw" },
	replaces: { name: markForTranslation("Changes how something happens"), icon: "lucide:replace" },
};

/** What an effect gives to one card, already counted (the enlarged card, the card menu). */
export function appliedText(a: AppliedEffect, t: T): string {
	const parts: string[] = [];
	if (a.base) parts.push(t("Base {power}/{toughness}", { power: a.base[0], toughness: a.base[1] }));
	if (a.power !== 0 || a.toughness !== 0) parts.push(`${signed(a.power)}/${signed(a.toughness)}`);
	parts.push(...a.traits.map((k) => counterName(k, t)));
	for (const [k, n] of Object.entries(a.counters))
		parts.push(`${counterName(k, t)}${n !== 1 ? ` ×${n}` : ""}`);
	if (a.losesAbilities) parts.push(t("Loses its abilities"));
	if (a.noUntap) parts.push(t("Doesn't untap"));
	return parts.join(" · ") || "+0/+0";
}

/** What a card gives to its pair (Soulbond), of what the table has understood of it. */
export function pairGivesText(c: CardView, t: T): string {
	return (c.origin?.info.offers ?? [])
		.flatMap(({ face, does }) =>
			face === c.face && does.type === "effect" && does.to.type === "pair"
				? [givesText(does.gives, t)]
				: [],
		)
		.join(" · ");
}

/** An offer of a card's text, as the table has understood it (what one tap will do). */
export function offerText(o: EffectOffer, t: T): string {
	const d = o.does;
	if (d.type === "empower") return t("Empower Jace {n}", { n: d.n ?? "X" });
	const lasts = t(LASTS_NAMES[d.lasts.type]);
	const permanent = d.lasts.type === "whileSource";
	if (d.type === "hold") {
		const what =
			d.kind === "exile" ? t("Exile something until it leaves") : t("Take control of something");
		return permanent ? what : `${what} · ${lasts}`;
	}
	const to =
		d.type === "chosen"
			? t("the ones you choose")
			: o.chooseType && d.to.type === "group"
				? `${filterText(d.to.filter, t)} · ${t("of the chosen type")}`
				: targetsText(d.to, {}, t);
	return [
		`${givesText(d.gives, t)} → ${to}`,
		d.type === "effect" && d.condition ? conditionText(d.condition, t) : "",
		permanent ? "" : lasts,
	]
		.filter(Boolean)
		.join(" · ");
}
