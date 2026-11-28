import { markForTranslation } from "@/components/language-provider";
import { isLang, localeOf } from "@/lib/languages";

/** Nombre y aspecto de cada color de maná (fijos: el color tiene significado). */
export const COLORS: Record<string, { nombre: string; chip: string; barra: string }> = {
	W: {
		nombre: markForTranslation("White"),
		chip: "bg-amber-100 text-amber-900",
		barra: "bg-amber-200",
	},
	U: { nombre: markForTranslation("Blue"), chip: "bg-sky-500 text-white", barra: "bg-sky-500" },
	B: {
		nombre: markForTranslation("Black"),
		chip: "bg-neutral-800 text-white",
		barra: "bg-neutral-600 dark:bg-neutral-400",
	},
	R: { nombre: markForTranslation("Red"), chip: "bg-red-600 text-white", barra: "bg-red-600" },
	G: {
		nombre: markForTranslation("Green"),
		chip: "bg-green-600 text-white",
		barra: "bg-green-600",
	},
	C: {
		nombre: markForTranslation("Colourless"),
		chip: "bg-stone-400 text-black",
		barra: "bg-stone-400",
	},
};

/** Los tipos principales, con el color con el que se apilan en la curva. */
export const TYPES: Record<string, { nombre: string; clase: string }> = {
	Creature: { nombre: markForTranslation("Creatures"), clase: "bg-emerald-500" },
	Planeswalker: { nombre: markForTranslation("Planeswalkers"), clase: "bg-amber-500" },
	Battle: { nombre: markForTranslation("Battles"), clase: "bg-orange-600" },
	Instant: { nombre: markForTranslation("Instants"), clase: "bg-sky-500" },
	Sorcery: { nombre: markForTranslation("Sorceries"), clase: "bg-rose-500" },
	Artifact: { nombre: markForTranslation("Artifacts"), clase: "bg-zinc-400" },
	Enchantment: { nombre: markForTranslation("Enchantments"), clase: "bg-violet-500" },
	Land: { nombre: markForTranslation("Lands"), clase: "bg-yellow-700" },
	Other: { nombre: markForTranslation("Other"), clase: "bg-pink-400" },
};

export const SUPERTYPES: Record<string, string> = {
	Legendary: markForTranslation("Legendary##plural"),
	Basic: markForTranslation("Basic"),
	Snow: markForTranslation("Snow"),
	World: markForTranslation("World"),
	Ongoing: markForTranslation("Ongoing"),
};

export const RARITIES: Record<string, string> = {
	common: markForTranslation("Common"),
	uncommon: markForTranslation("Uncommon"),
	rare: markForTranslation("Rare"),
	mythic: markForTranslation("Mythic"),
	special: markForTranslation("Special"),
	bonus: markForTranslation("Bonus"),
};

/** Las funciones que detecta Rust por el texto de reglas. */
export const ROLES: Record<string, { nombre: string; ayuda: string }> = {
	ramp: {
		nombre: markForTranslation("Ramp"),
		ayuda: markForTranslation(
			"Makes mana or puts lands onto the battlefield (rocks, mana creatures, Treasures…).",
		),
	},
	draw: {
		nombre: markForTranslation("Card draw"),
		ayuda: markForTranslation("Draws cards or exiles from the library to play them."),
	},
	removal: {
		nombre: markForTranslation("Removal"),
		ayuda: markForTranslation(
			"Destroys, exiles, deals damage to, bounces or makes someone sacrifice a target.",
		),
	},
	wipe: {
		nombre: markForTranslation("Board wipes"),
		ayuda: markForTranslation("Removes every creature (or permanent) at once."),
	},
	counter: {
		nombre: markForTranslation("Counterspells"),
		ayuda: markForTranslation("Counters spells or abilities."),
	},
	tutor: {
		nombre: markForTranslation("Tutors"),
		ayuda: markForTranslation("Searches the library for something that isn't a land."),
	},
	protection: {
		nombre: markForTranslation("Protection"),
		ayuda: markForTranslation("Gives hexproof, indestructible, protection or ward, or phases out."),
	},
	recursion: {
		nombre: markForTranslation("Recursion"),
		ayuda: markForTranslation(
			"Gets cards back from the graveyard or lets you play them from there.",
		),
	},
	tokens: { nombre: markForTranslation("Tokens"), ayuda: markForTranslation("Creates tokens.") },
	anthem: {
		nombre: markForTranslation("Anthems"),
		ayuda: markForTranslation("Gives +X/+X to creatures you control."),
	},
	lifegain: {
		nombre: markForTranslation("Lifegain"),
		ayuda: markForTranslation("You gain life, or it has lifelink."),
	},
	mill: {
		nombre: markForTranslation("Mill"),
		ayuda: markForTranslation("Puts cards from a library into a graveyard."),
	},
	extraTurn: {
		nombre: markForTranslation("Extra turns"),
		ayuda: markForTranslation("Gives an extra turn."),
	},
	landDenial: {
		nombre: markForTranslation("Land destruction"),
		ayuda: markForTranslation("Destroys or sacrifices lands en masse, or stops them untapping."),
	},
};

export const DECK_KIND_NAMES: Record<string, string> = {
	commander: markForTranslation("Commander (100)"),
	constructed: markForTranslation("Constructed (60)"),
	limited: markForTranslation("Limited (40)"),
};

/** Los brackets de Commander (los oficiales). */
export const BRACKETS: Record<number, { nombre: string; ayuda: string }> = {
	2: {
		nombre: markForTranslation("Core"),
		ayuda: markForTranslation(
			"No Game Changers, no mass land destruction and no chained extra turns. (Bracket 1, Exhibition, depends on the deck's theme and can't be worked out.)",
		),
	},
	3: {
		nombre: markForTranslation("Upgraded"),
		ayuda: markForTranslation(
			"Up to three Game Changers, no mass land destruction and no early two-card combos.",
		),
	},
	4: {
		nombre: markForTranslation("Optimized"),
		ayuda: markForTranslation(
			"No restrictions: more than three Game Changers or mass land destruction.",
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
