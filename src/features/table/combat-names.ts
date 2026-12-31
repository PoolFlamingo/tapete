import type { AttackReason } from "@/bindings/AttackReason";
import type { BlockProblem } from "@/bindings/BlockProblem";
import type { BlockReason } from "@/bindings/BlockReason";
import { markForTranslation } from "@/components/language-provider";
import { KEYWORDS } from "./colors";

type Translate = (text: string, vars?: Record<string, string | number>) => string;

/**
 * **The names of combat** (the combat assistance, `table_engine::combat`): the game stores
 * each trait and player effect in its English canonical form (`combat/traits.rs`) and the
 * screen writes it in the interface language. The keywords with a name of their own are in
 * `KEYWORDS` (`colors.ts`); here go the marks without a keyword, the ones with a number or a
 * parameter, and the effects of a player.
 */

/** Marks that are not keywords, put on a creature like the keyword counters. */
export const COMBAT_MARKS: { kind: string; name: string }[] = [
	{ kind: "Damage by toughness", name: markForTranslation("Deals damage by toughness") },
	{ kind: "Can't be blocked", name: markForTranslation("Can't be blocked") },
	{ kind: "Can't block", name: markForTranslation("Can't block") },
	{ kind: "Blocks any number", name: markForTranslation("Can block any number") },
	{
		kind: "Blocks an additional creature",
		name: markForTranslation("Can block an additional creature"),
	},
	{ kind: "Blocks only flyers", name: markForTranslation("Can only block flyers") },
	{ kind: "Attacks despite defender", name: markForTranslation("Attacks despite defender") },
	{ kind: "Must be blocked", name: markForTranslation("Must be blocked") },
	{ kind: "Blocked by one at most", name: markForTranslation("Blocked by one at most") },
];

/** The keywords with a number (`Toxic 2`): the name has `{n}`. */
export const NUMBERED_KEYWORDS: { kind: string; name: string }[] = [
	{ kind: "Toxic", name: markForTranslation("Toxic {n}") },
	{ kind: "Poisonous", name: markForTranslation("Poisonous {n}") },
	{ kind: "Afflict", name: markForTranslation("Afflict {n}") },
	{ kind: "Bushido", name: markForTranslation("Bushido {n}") },
	{ kind: "Rampage", name: markForTranslation("Rampage {n}") },
	{ kind: "Annihilator", name: markForTranslation("Annihilator {n}") },
];

/** What a protection can be from, in the canonical form's words. */
export const PROTECTIONS: { kind: string; name: string }[] = [
	{ kind: "white", name: markForTranslation("Protection from white") },
	{ kind: "blue", name: markForTranslation("Protection from blue") },
	{ kind: "black", name: markForTranslation("Protection from black") },
	{ kind: "red", name: markForTranslation("Protection from red") },
	{ kind: "green", name: markForTranslation("Protection from green") },
	{ kind: "creatures", name: markForTranslation("Protection from creatures") },
	{ kind: "everything", name: markForTranslation("Protection from everything") },
];

/** The landwalks, by land subtype. */
export const LANDWALKS: { kind: string; name: string }[] = [
	{ kind: "Plains", name: markForTranslation("Plainswalk") },
	{ kind: "Island", name: markForTranslation("Islandwalk") },
	{ kind: "Swamp", name: markForTranslation("Swampwalk") },
	{ kind: "Mountain", name: markForTranslation("Mountainwalk") },
	{ kind: "Forest", name: markForTranslation("Forestwalk") },
	{ kind: "Desert", name: markForTranslation("Desertwalk") },
];

/** The effects on combat that a player can have (`Player.combat_effects`). */
export const PLAYER_EFFECTS: { kind: string; name: string; numbered?: boolean }[] = [
	{ kind: "Prevent combat damage", name: markForTranslation("Prevent all combat damage") },
	{
		kind: "Prevent combat damage to me",
		name: markForTranslation("Prevent the combat damage dealt to me"),
	},
	{ kind: "No damage to my creatures", name: markForTranslation("No damage to my creatures") },
	{ kind: "No damage to my attackers", name: markForTranslation("No damage to my attackers") },
	{ kind: "My creatures can't block", name: markForTranslation("My creatures can't block") },
	{ kind: "Creatures can't block", name: markForTranslation("No creature can block") },
	{ kind: "Can't be attacked", name: markForTranslation("Creatures can't attack me") },
	{ kind: "Double damage", name: markForTranslation("My damage is doubled") },
	{ kind: "Triple damage", name: markForTranslation("My damage is tripled") },
	{
		kind: "Attack tax",
		name: markForTranslation("Attacking me costs {n} per creature"),
		numbered: true,
	},
	{
		kind: "Damage +",
		name: markForTranslation("My damage to opponents +{n}"),
		numbered: true,
	},
];

/** The canonical form of a numbered player effect (`Attack tax 2`, `Damage +2 to opponents`). */
export function playerEffectKind(kind: string, n: number): string {
	return kind === "Damage +" ? `Damage +${n} to opponents` : `${kind} ${n}`;
}

const strip = (s: string) => s.trim().replace(/^~/, "").trim();
const eq = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** The name of a combat trait or mark (`Toxic 2`, `Islandwalk`…), or `null` if it is not one. */
export function traitName(raw: string, t: Translate): string | null {
	const s = strip(raw);
	const simple = [...KEYWORDS, ...COMBAT_MARKS].find((k) => eq(k.kind, s));
	if (simple) return t(simple.name);
	for (const k of NUMBERED_KEYWORDS) {
		const m = new RegExp(`^${k.kind}\\s+(\\d+)$`, "i").exec(s);
		if (m) return t(k.name, { n: Number(m[1]) });
	}
	const protection = /^protection from (.+)$/i.exec(s);
	if (protection) {
		const p = PROTECTIONS.find((x) => eq(x.kind, protection[1]));
		return p ? t(p.name) : null;
	}
	const walk = /^(.+)walk$/i.exec(s);
	if (walk) {
		const w = LANDWALKS.find((x) => eq(x.kind, walk[1]));
		return w ? t(w.name) : null;
	}
	return null;
}

/** The name of a player effect (`~` = only this turn, which the caller shows apart). */
export function effectName(raw: string, t: Translate): string {
	const s = strip(raw);
	const simple = PLAYER_EFFECTS.find((e) => !e.numbered && eq(e.kind, s));
	if (simple) return t(simple.name);
	const tax = /^attack tax\s+(\d+)$/i.exec(s);
	if (tax) return t("Attacking me costs {n} per creature", { n: Number(tax[1]) });
	const bonus = /^damage \+(\d+) to opponents$/i.exec(s);
	if (bonus) return t("My damage to opponents +{n}", { n: Number(bonus[1]) });
	return s;
}

/** Why a block is probably illegal, in words. */
export const BLOCK_PROBLEMS: Record<BlockProblem, string> = {
	tapped: markForTranslation("it is tapped"),
	cantBlock: markForTranslation("it can't block"),
	noBlocking: markForTranslation("no creature can block now"),
	tooManyBlocks: markForTranslation("it already blocks as many as it can"),
	onlyFlyers: markForTranslation("it can only block flyers"),
	flying: markForTranslation("it has flying (it needs flying or reach)"),
	shadow: markForTranslation("shadow only blocks and is blocked by shadow"),
	horsemanship: markForTranslation("it has horsemanship"),
	fear: markForTranslation("it has fear (only artifacts or black creatures)"),
	intimidate: markForTranslation("it has intimidate (only artifacts or creatures sharing a color)"),
	skulk: markForTranslation("it has skulk (only creatures with less or equal power)"),
	landwalk: markForTranslation("it has landwalk and you control that land"),
	protection: markForTranslation("it has protection from it"),
	cantBeBlocked: markForTranslation("it can't be blocked"),
	diving: markForTranslation("it is diving"),
};

/** Why a creature of a ghost attacks (`table_engine::ghosts::AttackReason`). */
export const ATTACK_REASONS: Record<AttackReason, string> = {
	open: markForTranslation("nothing of yours can block it"),
	safe: markForTranslation("no blocker of yours kills it"),
	trades: markForTranslation("whoever kills it dies too"),
	swarm: markForTranslation("they are more than your blockers"),
	lethal: markForTranslation("all together they would finish you"),
};

/** Why a creature of a ghost blocks (`table_engine::ghosts::BlockReason`), after its name. */
export const BLOCK_REASONS: Record<BlockReason, string> = {
	forced: markForTranslation("it has to block"),
	wins: markForTranslation("it kills the attacker and survives"),
	trades: markForTranslation("both would die"),
	gang: markForTranslation("they kill it together"),
	holds: markForTranslation("it stops the damage"),
	chump: markForTranslation("it sacrifices itself to save the ghost"),
};
