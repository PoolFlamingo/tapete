import type { Explanation } from "@/bindings/Explanation";
import type { Intensity } from "@/bindings/Intensity";
import type { ReactionKind } from "@/bindings/ReactionKind";
import type { SparringReaction } from "@/bindings/SparringReaction";
import { markForTranslation } from "@/components/language-provider";

/**
 * **The sparring in words.** Rust explains each reaction with keys and
 * parameters (`Explanation`, `table_engine::sparring::reactions`); here they are written
 * with `t()`. The numbers arrive already as text ("72", "1.4").
 */

type T = (source: string, vars?: Record<string, string | number>) => string;

/**
 * Games saved by 4.1 name keys, parameters and values in Spanish. Both spellings are read here;
 * card names are never touched.
 */
const KEYS: Record<string, string> = {
	contrarrestar: "counterSpell",
	barrer: "wipe",
	eliminar: "eliminate",
	devolver: "bounce",
	sacrificio: "sacrifice",
	reparto: "spread",
	ritmo: "pace",
	amenaza: "threat",
	criaturas: "creatures",
	intensidad: "intensity",
	probabilidad: "chance",
	modelo: "model",
};
const PARAMS: Record<string, string> = {
	ronda: "round",
	ritmo: "pace",
	carta: "card",
	peso: "weight",
	criaturas: "creatures",
	dano: "damage",
	aMano: "byHand",
	tipo: "kind",
	intensidad: "intensity",
};
const VALUES: Record<string, Record<string, string>> = {
	kind: {
		contrarrestar: "counterSpell",
		barrer: "wipe",
		eliminar: "eliminate",
		devolver: "bounce",
		sacrificio: "sacrifice",
	},
	intensity: { apagado: "off", suave: "gentle", realista: "realistic", despiadado: "ruthless" },
};
const renamed = (table: Record<string, string> | undefined, name: string) =>
	table && Object.hasOwn(table, name) ? table[name] : name;

export function inEnglish(e: Explanation): { key: string; params: Record<string, string> } {
	const params: Record<string, string> = {};
	for (const [old, value] of Object.entries(e.params)) {
		if (value === undefined) continue;
		const name = renamed(PARAMS, old);
		params[name] = renamed(VALUES[name], value);
	}
	return { key: renamed(KEYS, e.key), params };
}

export const INTENSITIES: { value: Intensity; name: string }[] = [
	{ value: "off", name: markForTranslation("Off") },
	{ value: "gentle", name: markForTranslation("Light##weight") },
	{ value: "realistic", name: markForTranslation("Realistic") },
	{ value: "ruthless", name: markForTranslation("Cutthroat") },
];

export function intensityName(i: Intensity, t: T): string {
	return t(INTENSITIES.find((x) => x.value === i)?.name ?? "Off");
}

/** What the reaction does, as a title ("Exiles your Metallic Mimic"). */
export function title(r: SparringReaction, target: string, t: T): string {
	const n = r.target.length;
	switch (r.kind) {
		case "eliminate":
			return r.exiles
				? t("Exiles your {card}", { card: target })
				: t("Destroys your {card}", { card: target });
		case "counterSpell":
			return t("Counters your {card}", { card: target });
		case "bounce":
			return t("Returns {card} to your hand", { card: target });
		case "sacrifice":
			return t("Forces you to sacrifice a creature");
		case "wipe": {
			// A damage wipe: only those that cannot take it fall.
			const { damage } = inEnglish(r.reason).params;
			if (damage !== undefined) {
				return t("{damage} damage to each creature: {n} die", { damage: damage, n });
			}
			return r.exiles
				? t("Exiles your {n} creatures", { n })
				: t("Destroys your {n} creatures", { n });
		}
	}
}

/** "Why now?". */
export function why(e: Explanation, t: T): string {
	const { key, params: p } = inEnglish(e);
	// The placeholders are those of the translated sentences.
	const vars = {
		round: p.round ?? "",
		pace: p.pace ?? "",
		card: p.card ?? "",
		weight: p.weight ?? "",
	};
	switch (key) {
		case "counterSpell":
			return t(
				"Round {round} is at {pace}% of the interaction peak, and {card} weighs {weight}× as a threat.",
				vars,
			);
		case "wipe": {
			const base = t(
				"Round {round} is at {pace}% of the board wipe peak, and you have {n} creatures on the battlefield.",
				{ ...vars, n: Number(p.creatures ?? 0) },
			);
			// Those with `*` toughness are not touched: the player resolves them.
			const toHand = Number(p.byHand ?? 0);
			return toHand > 0
				? `${base} ${t("{n} creatures with unknown toughness: you decide whether they die.", { n: toHand })}`
				: base;
		}
		default:
			return t(
				"Round {round} is at {pace}% of the removal peak, and {card} weighs {weight}× as a threat.",
				vars,
			);
	}
}

const SPREAD: Record<ReactionKind, string> = {
	eliminate: markForTranslation("Removal is {pct}% of all interaction"),
	counterSpell: markForTranslation("Counterspells are {pct}% of all interaction"),
	wipe: markForTranslation("Board wipes are {pct}% of all interaction"),
	bounce: markForTranslation("Bounce is {pct}% of all interaction"),
	sacrifice: markForTranslation("Forced sacrifices are {pct}% of all interaction"),
};

/** A "See why" line. */
export function baseLine(e: Explanation, t: T): string {
	const { key, params: p } = inEnglish(e);
	const pct = p.pct ?? "";
	switch (key) {
		case "spread":
			return t(SPREAD[p.kind as ReactionKind] ?? SPREAD.eliminate, { pct });
		case "pace":
			return t("Round {round} is at {pct}% of the peak for this kind of reaction", {
				round: p.round ?? "",
				pct,
			});
		case "threat":
			return t(
				"{card}'s weight as a threat: {weight}× (from its cost, whether it's the commander and what it does)",
				{ card: p.card ?? "", weight: p.weight ?? "" },
			);
		case "creatures":
			return t("Creatures on your battlefield: {count} (board wipes ×{mult})", {
				count: p.n ?? "0",
				mult: p.mult ?? "1",
			});
		case "intensity":
			return t("Intensity: {intensity}", {
				intensity: intensityName((p.intensity ?? "off") as Intensity, t),
			});
		case "chance":
			return t("Triggered with a {pct}% chance", { pct });
		case "model":
			return t(
				"The tables are a starting point to fine-tune by playing: they don't come from real games.",
			);
		default:
			return e.key;
	}
}

/** A reaction's summary in the panel ("Removed Metallic Mimic"). */
export function summary(r: SparringReaction, target: string, t: T): string {
	switch (r.kind) {
		case "eliminate":
			return t("Removed {card}", { card: target });
		case "counterSpell":
			return t("Countered {card}", { card: target });
		case "bounce":
			return t("Returned {card} to hand", { card: target });
		case "sacrifice":
			return t("Forced a creature sacrifice");
		case "wipe":
			return t("Wiped the board");
	}
}

/** The game log line. */
export function logLine(r: SparringReaction, target: string, t: T, card = r.card.name): string {
	const vars = { card, target };
	switch (r.kind) {
		case "eliminate":
			return r.exiles
				? t("The ghost exiles {target} with {card}", vars)
				: t("The ghost destroys {target} with {card}", vars);
		case "counterSpell":
			return t("The ghost counters {target} with {card}", vars);
		case "bounce":
			return t("The ghost returns {target} to hand with {card}", vars);
		case "sacrifice":
			return t("The ghost forces a creature sacrifice with {card}", vars);
		case "wipe":
			return t("The ghost wipes the board with {card}", vars);
	}
}
