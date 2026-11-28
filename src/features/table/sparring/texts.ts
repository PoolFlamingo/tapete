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
	{ valor: "apagado", nombre: markForTranslation("Desactivado") },
	{ valor: "suave", nombre: markForTranslation("Ligero") },
	{ valor: "realista", nombre: markForTranslation("Realista") },
	{ valor: "despiadado", nombre: markForTranslation("Despiadado") },
];

export function intensityName(i: Intensity, t: T): string {
	return t(INTENSITIES.find((x) => x.valor === i)?.nombre ?? "Desactivado");
}

/** Lo que hace la reacción, como título («Exilia tu Metallic Mimic»). */
export function title(r: SparringReaction, target: string, t: T): string {
	const n = r.objetivo.length;
	switch (r.tipo) {
		case "eliminar":
			return r.exilia
				? t("Exilia tu {carta}", { carta: target })
				: t("Destruye tu {carta}", { carta: target });
		case "contrarrestar":
			return t("Contrarresta tu {carta}", { carta: target });
		case "devolver":
			return t("Devuelve {carta} a tu mano", { carta: target });
		case "sacrificio":
			return t("Te obliga a sacrificar una criatura");
		case "barrer":
			// Un barrido de daño: solo caen las que no lo aguantan.
			if (r.porQue.params.dano !== undefined) {
				return t("{dano} de daño a cada criatura: caen {n}", { dano: r.porQue.params.dano, n });
			}
			return r.exilia
				? t("Exilia tus {n} criaturas", { n })
				: t("Destruye tus {n} criaturas", { n });
	}
}

/** «¿Por qué ahora?». */
export function why(e: Explanation, t: T): string {
	const p = e.params;
	switch (e.clave) {
		case "contrarrestar":
			return t(
				"La ronda {ronda} está en el {ritmo} % del pico de la interacción, y {carta} pesa {peso}× como amenaza.",
				p,
			);
		case "barrer": {
			const base = t(
				"La ronda {ronda} está en el {ritmo} % del pico de los barridos, y tienes {n} criaturas en el campo.",
				{ ...p, n: Number(p.criaturas ?? 0) },
			);
			// Las de resistencia `*` no las toca: las resuelve el jugador.
			const toHand = Number(p.aMano ?? 0);
			return toHand > 0
				? `${base} ${t("{n} criaturas con resistencia desconocida: decide tú si caen.", { n: toHand })}`
				: base;
		}
		default:
			return t(
				"La ronda {ronda} está en el {ritmo} % del pico de las eliminaciones, y {carta} pesa {peso}× como amenaza.",
				p,
			);
	}
}

const SPREAD: Record<ReactionKind, string> = {
	eliminar: markForTranslation("Las eliminaciones son el {pct} % de toda la interacción"),
	contrarrestar: markForTranslation("Los contrahechizos son el {pct} % de toda la interacción"),
	barrer: markForTranslation("Los barridos son el {pct} % de toda la interacción"),
	devolver: markForTranslation("Devolver a la mano es el {pct} % de toda la interacción"),
	sacrificio: markForTranslation("Los sacrificios forzados son el {pct} % de toda la interacción"),
};

/** Una línea de «Ver el porqué». */
export function baseLine(e: Explanation, t: T): string {
	const p = e.params;
	switch (e.clave) {
		case "reparto":
			return t(SPREAD[p.tipo as ReactionKind] ?? SPREAD.eliminar, p);
		case "ritmo":
			return t("La ronda {ronda} está en el {pct} % del pico de este tipo de reacción", p);
		case "amenaza":
			return t(
				"Peso de {carta} como amenaza: {peso}× (por su coste, si es el comandante y lo que hace)",
				p,
			);
		case "criaturas":
			return t("Criaturas en tu campo: {cuantas} (barridos ×{mult})", {
				cuantas: p.n ?? "0",
				mult: p.mult ?? "1",
			});
		case "intensidad":
			return t("Intensidad: {intensidad}", {
				intensidad: intensityName((p.intensidad ?? "apagado") as Intensity, t),
			});
		case "probabilidad":
			return t("Saltó con un {pct} % de probabilidad", p);
		case "modelo":
			return t(
				"Las tablas son un punto de partida para afinar jugando: no salen de partidas reales.",
			);
		default:
			return e.clave;
	}
}

/** El resumen de una reacción en el panel («Quitó Metallic Mimic»). */
export function summary(r: SparringReaction, target: string, t: T): string {
	switch (r.tipo) {
		case "eliminar":
			return t("Quitó {carta}", { carta: target });
		case "contrarrestar":
			return t("Contrarrestó {carta}", { carta: target });
		case "devolver":
			return t("Devolvió {carta} a la mano", { carta: target });
		case "sacrificio":
			return t("Obligó a sacrificar una criatura");
		case "barrer":
			return t("Barrió el campo");
	}
}

/** La línea del registro de la partida. */
export function logLine(r: SparringReaction, target: string, t: T, card = r.carta.nombre): string {
	const vars = { carta: card, objetivo: target };
	switch (r.tipo) {
		case "eliminar":
			return r.exilia
				? t("El fantasma exilia {objetivo} con {carta}", vars)
				: t("El fantasma destruye {objetivo} con {carta}", vars);
		case "contrarrestar":
			return t("El fantasma contrarresta {objetivo} con {carta}", vars);
		case "devolver":
			return t("El fantasma devuelve {objetivo} a la mano con {carta}", vars);
		case "sacrificio":
			return t("El fantasma obliga a sacrificar una criatura con {carta}", vars);
		case "barrer":
			return t("El fantasma barre el campo con {carta}", vars);
	}
}
