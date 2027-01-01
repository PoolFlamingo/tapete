import {
	CARD_COUNTERS,
	KEYWORDS,
	OTHER_COUNTERS,
	OTHER_KEYWORDS,
	PLAYER_COUNTERS,
	PT_COUNTERS,
} from "./colors";
import { COMBAT_MARKS, PROTECTIONS, traitName } from "./combat-names";

/**
 * **Temporary** counters: a kind that starts with `~` is lost at the end of the
 * turn (the engine deletes it, `table_engine::model::TEMP_PREFIX`). It applies to
 * counters and to keyword ones, so the screen always paints the name without the
 * prefix and with the clock.
 */
export const TEMP_PREFIX = "~";

export const isTemporary = (kind: string) => kind.startsWith(TEMP_PREFIX);

/** The kind without the temporary prefix. */
export const withoutTemporary = (kind: string) => (isTemporary(kind) ? kind.slice(1) : kind);

/** The kind as temporary (`on`) or as permanent. */
export const withTemporary = (kind: string, on: boolean) =>
	on ? `${TEMP_PREFIX}${withoutTemporary(kind)}` : withoutTemporary(kind);

/** A card's mana counters (`mana-W`…): the same kinds as the player ones. */
export const MANA_COUNTERS = PLAYER_COUNTERS.filter((c) => c.kind.startsWith("mana-"));

/** The colors the mana markers are painted with. */
export const MANA_COLORS: Record<string, string> = {
	W: "#fef3c7",
	U: "#38bdf8",
	B: "#57534e",
	R: "#ef4444",
	G: "#22c55e",
	C: "#a8a29e",
};

/** The mana letter of a kind (`mana-R` → `R`), or `null` if it is not mana. */
export function manaOf(kind: string): string | null {
	const m = /^mana-([WUBRGC])$/.exec(withoutTemporary(kind));
	return m?.[1] ?? null;
}

const KNOWN = new Map(
	[...CARD_COUNTERS, ...MANA_COUNTERS, ...OTHER_COUNTERS, ...KEYWORDS, ...OTHER_KEYWORDS].map(
		(c) => [c.kind, c.name],
	),
);

/**
 * The name shown for a counter or keyword kind (without the temporary prefix):
 * the translated one if it is in the catalog and, if the player typed it, as is.
 */
export function counterName(
	kind: string,
	t: (s: string, vars?: Record<string, string | number>) => string,
): string {
	const base = withoutTemporary(kind);
	const name = KNOWN.get(base);
	if (name) return t(name);
	// A combat mark or a keyword with a number (`Toxic 2`, `Islandwalk`, `Can't block`).
	return traitName(base, t) ?? base;
}

/**
 * The counter's name for the badge, in the language of the screen: whole if it is short (also the
 * power and toughness ones), and otherwise its first letters. `room` = letters that fit.
 */
export function shortLabel(name: string, room = 7): string {
	if (name.includes("/") || name.length <= room) return name.toUpperCase();
	return `${name.slice(0, Math.max(3, room - 1)).trimEnd()}.`.toUpperCase();
}

/** The name of a kind for the game log: a temporary one says so. */
export function logName(
	kind: string,
	t: (s: string, vars?: Record<string, string | number>) => string,
): string {
	const name = counterName(kind, t);
	return isTemporary(kind) ? `${name} (${t("Temporary").toLowerCase()})` : name;
}

/** How many custom counters are remembered (the most recent). */
export const MAX_CUSTOM = 40;

/**
 * The catalog's card counters, the ones "Add counter" offers (without the
 * keywords, which are something else: `typedAbility`).
 */
const CARD_COUNTER_NAMES = new Map(
	[
		...CARD_COUNTERS,
		...MANA_COUNTERS,
		...PT_COUNTERS.map((c) => ({ kind: c, name: c })),
		...OTHER_COUNTERS,
	].map((c) => [c.kind, c.name]),
);

/** Whether a kind (without the temporary prefix) is one of the catalog's card counters. */
export const isFromCatalog = (kind: string) => CARD_COUNTER_NAMES.has(withoutTemporary(kind));

const equals = (a: string, b: string) => a.toLocaleLowerCase() === b.toLocaleLowerCase();

/**
 * The kind of what is typed by hand: if it matches (ignoring case) the kind or
 * the translated name of one in the catalog, that one; otherwise, the text as
 * is. This way typing "Shield" (or its translated name) places the `shield`
 * counter, which is translated and painted like the others, and not a custom one
 * with the same name.
 */
export function typedKind(text: string, t: (s: string) => string): string {
	const clean = text.trim();
	if (!clean) return "";
	for (const [kind, name] of CARD_COUNTER_NAMES) {
		if (equals(kind, clean) || equals(t(name), clean)) return kind;
	}
	return clean;
}

/**
 * The ability that a text names, in the language of the interface or in English, or `null`. What
 * is written as a tag or as a counter with that name is put as the ability it is: a tag is only
 * a text, and «Defender» as a tag would do nothing in combat.
 */
export function typedAbility(text: string, t: (s: string) => string): string | null {
	const clean = text.trim();
	const known = [
		...KEYWORDS,
		...OTHER_KEYWORDS,
		...COMBAT_MARKS,
		// Alone, «white» is not a protection.
		...PROTECTIONS.map((k) => ({ ...k, kind: `Protection from ${k.kind}` })),
	];
	return known.find((k) => equals(k.kind, clean) || equals(t(k.name), clean))?.kind ?? null;
}

/**
 * The list of custom counters after using `kind`: if it is not in the catalog,
 * it goes first (without repeats, ignoring case, and without the temporary
 * prefix, which is a separate switch). Returns the same list if nothing changes.
 */
export function rememberCustom(list: string[], kind: string): string[] {
	const base = withoutTemporary(kind).trim();
	if (!base || isFromCatalog(base)) return list;
	if (list[0] === base) return list;
	return [base, ...list.filter((x) => !equals(x, base))].slice(0, MAX_CUSTOM);
}

/** Adds or removes `kind` (without the temporary prefix) from the favorites. */
export function toggleFavorite(list: string[], kind: string): string[] {
	const base = withoutTemporary(kind).trim();
	if (!base) return list;
	return list.includes(base) ? list.filter((x) => x !== base) : [...list, base];
}
