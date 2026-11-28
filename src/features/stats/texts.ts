import { markForTranslation } from "@/components/language-provider";
import { isLang, localeOf } from "@/lib/languages";

/** Name and look of each mana color (fixed: the color has meaning). */
export const COLORS: Record<string, { name: string; chip: string; bar: string }> = {
	W: {
		name: markForTranslation("White"),
		chip: "bg-amber-100 text-amber-900",
		bar: "bg-amber-200",
	},
	U: { name: markForTranslation("Blue"), chip: "bg-sky-500 text-white", bar: "bg-sky-500" },
	B: {
		name: markForTranslation("Black"),
		chip: "bg-neutral-800 text-white",
		bar: "bg-neutral-600 dark:bg-neutral-400",
	},
	R: { name: markForTranslation("Red"), chip: "bg-red-600 text-white", bar: "bg-red-600" },
	G: {
		name: markForTranslation("Green"),
		chip: "bg-green-600 text-white",
		bar: "bg-green-600",
	},
	C: {
		name: markForTranslation("Colourless"),
		chip: "bg-stone-400 text-black",
		bar: "bg-stone-400",
	},
};

/** The main types, with the color they are stacked with in the curve. */
export const TYPES: Record<string, { name: string; className: string }> = {
	Creature: { name: markForTranslation("Creatures"), className: "bg-emerald-500" },
	Planeswalker: { name: markForTranslation("Planeswalkers"), className: "bg-amber-500" },
	Battle: { name: markForTranslation("Battles"), className: "bg-orange-600" },
	Instant: { name: markForTranslation("Instants"), className: "bg-sky-500" },
	Sorcery: { name: markForTranslation("Sorceries"), className: "bg-rose-500" },
	Artifact: { name: markForTranslation("Artifacts"), className: "bg-zinc-400" },
	Enchantment: { name: markForTranslation("Enchantments"), className: "bg-violet-500" },
	Land: { name: markForTranslation("Lands"), className: "bg-yellow-700" },
	Other: { name: markForTranslation("Other"), className: "bg-pink-400" },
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

/** The roles Rust detects from the rules text. */
export const ROLES: Record<string, { name: string; help: string }> = {
	ramp: {
		name: markForTranslation("Ramp"),
		help: markForTranslation(
			"Makes mana or puts lands onto the battlefield (rocks, mana creatures, Treasures…).",
		),
	},
	draw: {
		name: markForTranslation("Card draw"),
		help: markForTranslation("Draws cards or exiles from the library to play them."),
	},
	removal: {
		name: markForTranslation("Removal"),
		help: markForTranslation(
			"Destroys, exiles, deals damage to, bounces or makes someone sacrifice a target.",
		),
	},
	wipe: {
		name: markForTranslation("Board wipes"),
		help: markForTranslation("Removes every creature (or permanent) at once."),
	},
	counter: {
		name: markForTranslation("Counterspells"),
		help: markForTranslation("Counters spells or abilities."),
	},
	tutor: {
		name: markForTranslation("Tutors"),
		help: markForTranslation("Searches the library for something that isn't a land."),
	},
	protection: {
		name: markForTranslation("Protection"),
		help: markForTranslation("Gives hexproof, indestructible, protection or ward, or phases out."),
	},
	recursion: {
		name: markForTranslation("Recursion"),
		help: markForTranslation(
			"Gets cards back from the graveyard or lets you play them from there.",
		),
	},
	tokens: { name: markForTranslation("Tokens"), help: markForTranslation("Creates tokens.") },
	anthem: {
		name: markForTranslation("Anthems"),
		help: markForTranslation("Gives +X/+X to creatures you control."),
	},
	lifegain: {
		name: markForTranslation("Lifegain"),
		help: markForTranslation("You gain life, or it has lifelink."),
	},
	mill: {
		name: markForTranslation("Mill"),
		help: markForTranslation("Puts cards from a library into a graveyard."),
	},
	extraTurn: {
		name: markForTranslation("Extra turns"),
		help: markForTranslation("Gives an extra turn."),
	},
	landDenial: {
		name: markForTranslation("Land destruction"),
		help: markForTranslation("Destroys or sacrifices lands en masse, or stops them untapping."),
	},
};

export const DECK_KIND_NAMES: Record<string, string> = {
	commander: markForTranslation("Commander (100)"),
	constructed: markForTranslation("Constructed (60)"),
	limited: markForTranslation("Limited (40)"),
};

/** The Commander brackets (the official ones). */
export const BRACKETS: Record<number, { name: string; help: string }> = {
	2: {
		name: markForTranslation("Core"),
		help: markForTranslation(
			"No Game Changers, no mass land destruction and no chained extra turns. (Bracket 1, Exhibition, depends on the deck's theme and can't be worked out.)",
		),
	},
	3: {
		name: markForTranslation("Upgraded"),
		help: markForTranslation(
			"Up to three Game Changers, no mass land destruction and no early two-card combos.",
		),
	},
	4: {
		name: markForTranslation("Optimized"),
		help: markForTranslation(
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
