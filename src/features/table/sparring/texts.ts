import type { Explanation } from "@/bindings/Explanation";
import type { Intensity } from "@/bindings/Intensity";
import type { ReactionKind } from "@/bindings/ReactionKind";
import type { SparringReaction } from "@/bindings/SparringReaction";
import { markForTranslation } from "@/components/language-provider";

/**
 * **El sparring en palabras.** Rust explica cada reacción con claves y
 * parámetros (`Explicacion`, `mesa::sparring::reacciones`); aquí se
 * escriben con `t()`. Los números llegan ya como texto («72», «1.4»).
 */

type T = (source: string, vars?: Record<string, string | number>) => string;

export const INTENSITIES: { valor: Intensity; nombre: string }[] = [
	{ valor: "apagado", nombre: markForTranslation("Off") },
	{ valor: "suave", nombre: markForTranslation("Light##weight") },
	{ valor: "realista", nombre: markForTranslation("Realistic") },
	{ valor: "despiadado", nombre: markForTranslation("Cutthroat") },
];

export function intensityName(i: Intensity, t: T): string {
	return t(INTENSITIES.find((x) => x.valor === i)?.nombre ?? "Off");
}

/** Lo que hace la reacción, como título («Exilia tu Metallic Mimic»). */
export function title(r: SparringReaction, target: string, t: T): string {
	const n = r.objetivo.length;
	switch (r.tipo) {
		case "eliminar":
			return r.exilia
				? t("Exiles your {carta}", { carta: target })
				: t("Destroys your {carta}", { carta: target });
		case "contrarrestar":
			return t("Counters your {carta}", { carta: target });
		case "devolver":
			return t("Returns {carta} to your hand", { carta: target });
		case "sacrificio":
			return t("Forces you to sacrifice a creature");
		case "barrer":
			// Un barrido de daño: solo caen las que no lo aguantan.
			if (r.porQue.params.dano !== undefined) {
				return t("{dano} damage to each creature: {n} die", { dano: r.porQue.params.dano, n });
			}
			return r.exilia
				? t("Exiles your {n} creatures", { n })
				: t("Destroys your {n} creatures", { n });
	}
}

/** «¿Por qué ahora?». */
export function why(e: Explanation, t: T): string {
	const p = e.params;
	switch (e.clave) {
		case "contrarrestar":
			return t(
				"Round {ronda} is at {ritmo}% of the interaction peak, and {carta} weighs {peso}× as a threat.",
				p,
			);
		case "barrer": {
			const base = t(
				"Round {ronda} is at {ritmo}% of the board wipe peak, and you have {n} creatures on the battlefield.",
				{ ...p, n: Number(p.criaturas ?? 0) },
			);
			// Las de resistencia `*` no las toca: las resuelve el jugador.
			const toHand = Number(p.aMano ?? 0);
			return toHand > 0
				? `${base} ${t("{n} creatures with unknown toughness: you decide whether they die.", { n: toHand })}`
				: base;
		}
		default:
			return t(
				"Round {ronda} is at {ritmo}% of the removal peak, and {carta} weighs {peso}× as a threat.",
				p,
			);
	}
}

const SPREAD: Record<ReactionKind, string> = {
	eliminar: markForTranslation("Removal is {pct}% of all interaction"),
	contrarrestar: markForTranslation("Counterspells are {pct}% of all interaction"),
	barrer: markForTranslation("Board wipes are {pct}% of all interaction"),
	devolver: markForTranslation("Bounce is {pct}% of all interaction"),
	sacrificio: markForTranslation("Forced sacrifices are {pct}% of all interaction"),
};

/** Una línea de «Ver el porqué». */
export function baseLine(e: Explanation, t: T): string {
	const p = e.params;
	switch (e.clave) {
		case "reparto":
			return t(SPREAD[p.tipo as ReactionKind] ?? SPREAD.eliminar, p);
		case "ritmo":
			return t("Round {ronda} is at {pct}% of the peak for this kind of reaction", p);
		case "amenaza":
			return t(
				"{carta}'s weight as a threat: {peso}× (from its cost, whether it's the commander and what it does)",
				p,
			);
		case "criaturas":
			return t("Creatures on your battlefield: {cuantas} (board wipes ×{mult})", {
				cuantas: p.n ?? "0",
				mult: p.mult ?? "1",
			});
		case "intensidad":
			return t("Intensity: {intensidad}", {
				intensidad: intensityName((p.intensidad ?? "apagado") as Intensity, t),
			});
		case "probabilidad":
			return t("Triggered with a {pct}% chance", p);
		case "modelo":
			return t(
				"The tables are a starting point to fine-tune by playing: they don't come from real games.",
			);
		default:
			return e.clave;
	}
}

/** El resumen de una reacción en el panel («Quitó Metallic Mimic»). */
export function summary(r: SparringReaction, target: string, t: T): string {
	switch (r.tipo) {
		case "eliminar":
			return t("Removed {carta}", { carta: target });
		case "contrarrestar":
			return t("Countered {carta}", { carta: target });
		case "devolver":
			return t("Returned {carta} to hand", { carta: target });
		case "sacrificio":
			return t("Forced a creature sacrifice");
		case "barrer":
			return t("Wiped the board");
	}
}

/** La línea del registro de la partida. */
export function logLine(r: SparringReaction, target: string, t: T, card = r.carta.nombre): string {
	const vars = { carta: card, objetivo: target };
	switch (r.tipo) {
		case "eliminar":
			return r.exilia
				? t("The ghost exiles {objetivo} with {carta}", vars)
				: t("The ghost destroys {objetivo} with {carta}", vars);
		case "contrarrestar":
			return t("The ghost counters {objetivo} with {carta}", vars);
		case "devolver":
			return t("The ghost returns {objetivo} to hand with {carta}", vars);
		case "sacrificio":
			return t("The ghost forces a creature sacrifice with {carta}", vars);
		case "barrer":
			return t("The ghost wipes the board with {carta}", vars);
	}
}
