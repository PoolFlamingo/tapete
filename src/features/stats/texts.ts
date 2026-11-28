import { markForTranslation } from "@/components/language-provider";
import { isLang, localeOf } from "@/lib/languages";

/** Nombre y aspecto de cada color de maná (fijos: el color tiene significado). */
export const COLORS: Record<string, { nombre: string; chip: string; barra: string }> = {
	W: {
		nombre: markForTranslation("Blanco"),
		chip: "bg-amber-100 text-amber-900",
		barra: "bg-amber-200",
	},
	U: { nombre: markForTranslation("Azul"), chip: "bg-sky-500 text-white", barra: "bg-sky-500" },
	B: {
		nombre: markForTranslation("Negro"),
		chip: "bg-neutral-800 text-white",
		barra: "bg-neutral-600 dark:bg-neutral-400",
	},
	R: { nombre: markForTranslation("Rojo"), chip: "bg-red-600 text-white", barra: "bg-red-600" },
	G: {
		nombre: markForTranslation("Verde"),
		chip: "bg-green-600 text-white",
		barra: "bg-green-600",
	},
	C: {
		nombre: markForTranslation("Incoloro"),
		chip: "bg-stone-400 text-black",
		barra: "bg-stone-400",
	},
};

/** Los tipos principales, con el color con el que se apilan en la curva. */
export const TYPES: Record<string, { nombre: string; clase: string }> = {
	Creature: { nombre: markForTranslation("Criaturas"), clase: "bg-emerald-500" },
	Planeswalker: { nombre: markForTranslation("Planeswalkers"), clase: "bg-amber-500" },
	Battle: { nombre: markForTranslation("Batallas"), clase: "bg-orange-600" },
	Instant: { nombre: markForTranslation("Instantáneos"), clase: "bg-sky-500" },
	Sorcery: { nombre: markForTranslation("Conjuros"), clase: "bg-rose-500" },
	Artifact: { nombre: markForTranslation("Artefactos"), clase: "bg-zinc-400" },
	Enchantment: { nombre: markForTranslation("Encantamientos"), clase: "bg-violet-500" },
	Land: { nombre: markForTranslation("Tierras"), clase: "bg-yellow-700" },
	Other: { nombre: markForTranslation("Otros"), clase: "bg-pink-400" },
};

export const SUPERTYPES: Record<string, string> = {
	Legendary: markForTranslation("Legendarias"),
	Basic: markForTranslation("Básicas"),
	Snow: markForTranslation("Nevadas"),
	World: markForTranslation("Mundo"),
	Ongoing: markForTranslation("En curso"),
};

export const RARITIES: Record<string, string> = {
	common: markForTranslation("Común"),
	uncommon: markForTranslation("Infrecuente"),
	rare: markForTranslation("Rara"),
	mythic: markForTranslation("Mítica"),
	special: markForTranslation("Especial"),
	bonus: markForTranslation("Bonus"),
};

/** Las funciones que detecta Rust por el texto de reglas. */
export const ROLES: Record<string, { nombre: string; ayuda: string }> = {
	ramp: {
		nombre: markForTranslation("Rampa"),
		ayuda: markForTranslation(
			"Da maná o pone tierras en juego (piedras, criaturas de maná, Tesoros…).",
		),
	},
	draw: {
		nombre: markForTranslation("Robo"),
		ayuda: markForTranslation("Roba cartas o exilia de la biblioteca para jugarlas."),
	},
	removal: {
		nombre: markForTranslation("Eliminación"),
		ayuda: markForTranslation(
			"Destruye, exilia, hace daño, devuelve a la mano o hace sacrificar un objetivo.",
		),
	},
	wipe: {
		nombre: markForTranslation("Barridos"),
		ayuda: markForTranslation("Elimina todas las criaturas (o permanentes) a la vez."),
	},
	counter: {
		nombre: markForTranslation("Contrahechizos"),
		ayuda: markForTranslation("Contrarresta hechizos o habilidades."),
	},
	tutor: {
		nombre: markForTranslation("Tutores"),
		ayuda: markForTranslation("Busca en la biblioteca algo que no es una tierra."),
	},
	protection: {
		nombre: markForTranslation("Protección"),
		ayuda: markForTranslation(
			"Da antimaleficio, indestructible, protección, custodia o hace fasear.",
		),
	},
	recursion: {
		nombre: markForTranslation("Recursión"),
		ayuda: markForTranslation("Recupera cartas del cementerio o deja jugarlas desde allí."),
	},
	tokens: { nombre: markForTranslation("Fichas"), ayuda: markForTranslation("Crea fichas.") },
	anthem: {
		nombre: markForTranslation("Potenciadores"),
		ayuda: markForTranslation("Da +X/+X a las criaturas que controlas."),
	},
	lifegain: {
		nombre: markForTranslation("Ganar vidas"),
		ayuda: markForTranslation("Ganas vidas o tiene vínculo vital."),
	},
	mill: {
		nombre: markForTranslation("Moler"),
		ayuda: markForTranslation("Pone cartas de la biblioteca en el cementerio."),
	},
	extraTurn: {
		nombre: markForTranslation("Turnos extra"),
		ayuda: markForTranslation("Da un turno adicional."),
	},
	landDenial: {
		nombre: markForTranslation("Destrucción de tierras"),
		ayuda: markForTranslation(
			"Destruye o hace sacrificar tierras en masa, o no las deja enderezar.",
		),
	},
};

export const DECK_KIND_NAMES: Record<string, string> = {
	commander: markForTranslation("Commander (100)"),
	constructed: markForTranslation("Construido (60)"),
	limited: markForTranslation("Limitado (40)"),
};

/** Los brackets de Commander (los oficiales). */
export const BRACKETS: Record<number, { nombre: string; ayuda: string }> = {
	2: {
		nombre: markForTranslation("Núcleo"),
		ayuda: markForTranslation(
			"Sin Game Changers, sin destrucción masiva de tierras y sin encadenar turnos extra. (El 1, Exhibición, depende del tema del mazo y no se puede deducir.)",
		),
	},
	3: {
		nombre: markForTranslation("Mejorado"),
		ayuda: markForTranslation(
			"Hasta tres Game Changers, sin destrucción masiva de tierras ni combos de dos cartas tempranos.",
		),
	},
	4: {
		nombre: markForTranslation("Optimizado"),
		ayuda: markForTranslation(
			"Sin restricciones: más de tres Game Changers o destrucción masiva de tierras.",
		),
	},
};

export type Currency = "eur" | "usd";

export function currencyFormat(lang: string, currency: Currency) {
	return new Intl.NumberFormat(localeOf(isLang(lang) ? lang : "en"), {
		style: "currency",
		currency: currency === "eur" ? "EUR" : "USD",
	});
}
