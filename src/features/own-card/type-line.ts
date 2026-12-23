/**
 * The English type line of a card written by hand, chosen by its words: the types are buttons (so
 * the statistics and the table always understand them, whatever the language of the app) and the
 * subtypes a text. Rust tidies it (`tapete_core::design::own_card`).
 */

/** The words before the dash, in the order the cards print them. */
export const TYPE_WORDS = [
	"Token",
	"Basic",
	"Legendary",
	"Snow",
	"Kindred",
	"Enchantment",
	"Artifact",
	"Land",
	"Creature",
	"Planeswalker",
	"Battle",
	"Instant",
	"Sorcery",
] as const;
export type TypeWord = (typeof TYPE_WORDS)[number];

const DASH = " — ";

/** The words before the dash and the text after it, as written. */
function split(line: string): { head: string[]; subtypes: string } {
	const i = line.indexOf("—");
	const head = (i < 0 ? line : line.slice(0, i)).split(/\s+/).filter(Boolean);
	// Only the space after the dash: the one being typed at the end stays.
	return { head, subtypes: i < 0 ? "" : line.slice(i + 1).replace(/^ /, "") };
}

export function typesOf(line: string): TypeWord[] {
	const { head } = split(line);
	return TYPE_WORDS.filter((w) => head.includes(w));
}

export const subtypesOf = (line: string) => split(line).subtypes;

const join = (head: string[], subtypes: string) =>
	subtypes ? `${head.join(" ")}${DASH}${subtypes}`.trimStart() : head.join(" ");

/** Puts a type or takes it away. What is not a known word stays in front, as it was. */
export function toggleType(line: string, word: TypeWord): string {
	const { head, subtypes } = split(line);
	const has = head.includes(word);
	const known = TYPE_WORDS.filter((w) => (w === word ? !has : head.includes(w)));
	const other = head.filter((w) => !(TYPE_WORDS as readonly string[]).includes(w));
	return join([...other, ...known], subtypes);
}

export const withSubtypes = (line: string, subtypes: string) => join(split(line).head, subtypes);

/** Which figures the card has, by its type. */
export function figuresOf(line: string): "pt" | "loyalty" | "defense" | null {
	const types = typesOf(line);
	if (types.includes("Creature") || /\b(Vehicle|Spacecraft)\b/.test(subtypesOf(line))) return "pt";
	if (types.includes("Planeswalker")) return "loyalty";
	if (types.includes("Battle")) return "defense";
	return null;
}
