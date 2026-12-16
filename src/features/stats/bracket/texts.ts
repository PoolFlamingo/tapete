import type { Bracket } from "@/bindings/Bracket";
import type { BracketConfidence } from "@/bindings/BracketConfidence";
import type { BracketReport } from "@/bindings/BracketReport";
import type { BracketRule } from "@/bindings/BracketRule";
import type { ComboOutcome } from "@/bindings/ComboOutcome";
import type { PowerPart } from "@/bindings/PowerPart";
import type { WinBy } from "@/bindings/WinBy";
import { markForTranslation } from "@/components/language-provider";
import type { Vars } from "@/i18n/translate";
import { BRACKETS } from "../texts";

type T = (source: string, vars?: Vars) => string;

/** Names of what Rust says with keys (`tapete_core::stats::{bracket, combos, goldfish, power}`). */

export const RULES: Record<BracketRule, string> = {
	combos: markForTranslation("Two-card combos"),
	gameChangers: markForTranslation("Game Changers"),
	fastMana: markForTranslation("Game Changers of fast mana"),
	extraTurns: markForTranslation("Extra turns"),
	landDenial: markForTranslation("Mass land denial"),
};

export const OUTCOMES: Record<ComboOutcome, { name: string; icon: string }> = {
	win: { name: markForTranslation("Ends the game"), icon: "game-icons:laurel-crown" },
	loop: { name: markForTranslation("Endless loop"), icon: "ph:infinity-bold" },
	lock: { name: markForTranslation("Lock##combo"), icon: "game-icons:padlock" },
	other: { name: markForTranslation("Other effect"), icon: "game-icons:magic-swirl" },
};

export const WINS: Record<WinBy, string> = {
	combat: markForTranslation("Combat"),
	commanderDamage: markForTranslation("Commander damage"),
	poison: markForTranslation("Poison"),
	combo: markForTranslation("Combo"),
};

export const PARTS: Record<PowerPart, string> = {
	clock: markForTranslation("How fast it wins"),
	interaction: markForTranslation("Interaction"),
	mana: markForTranslation("Mana"),
	tutors: markForTranslation("Tutors"),
	draw: markForTranslation("Card draw"),
	cost: markForTranslation("Average cost"),
};

export const CONFIDENCE: Record<
	BracketConfidence,
	{ name: string; help: string; className: string }
> = {
	firm: {
		name: markForTranslation("Firm"),
		help: markForTranslation("Its cards and combos leave no doubt."),
		className: "border-green-600/50 text-green-700 dark:text-green-400",
	},
	borderline: {
		name: markForTranslation("Borderline"),
		help: markForTranslation("It has doubtful combos: if they counted, the bracket would go up."),
		className: "border-amber-600/50 text-amber-700 dark:text-amber-400",
	},
	low: {
		name: markForTranslation("Not sure"),
		help: markForTranslation("The combos haven't been checked, or there are cards without data."),
		className: "border-destructive/50 text-destructive",
	},
};

/** The last turn the games get to (`goldfish::MAX_TURNS`). */
const LAST_TURN = 15;

/** «Turn 7» or, if the middle game does not get there, «After turn 15». */
export function turnText(t: T, turn: number | null): string {
	return turn === null ? t("After turn {n}", { n: String(LAST_TURN) }) : t("Turn {n}", { n: turn });
}

/** «4 · High-Power»; 1 is never worked out, but a deck can play like one. */
export function bracketName(level: number): string {
	return `${level} · ${level === 1 ? "Exhibition" : (BRACKETS[level]?.name ?? "")}`;
}

/**
 * What to tell the table before playing, in one line. Without the report (still being worked out),
 * only what the rules say.
 */
export function tableText(t: T, b: Bracket, r: BracketReport | null): string {
	const clear = b.combos.filter((c) => c.weight === "counts");
	// Three at most, and «…».
	const names = (list: typeof clear) =>
		[...list.slice(0, 3).map((c) => c.cards.map((x) => x.name).join(" + ")), "…"]
			.slice(0, list.length > 3 ? 4 : list.length)
			.join(", ");
	const combos = clear.filter((c) => !c.dismissed);
	// They do not count, but they are there: the table hears of them all the same.
	const notMeant = clear.filter((c) => c.dismissed);
	const parts = [t("Bracket {n}", { n: bracketName(b.level) })];
	if (r && r.playsLike !== b.level) parts.push(t("plays like a {n}", { n: r.playsLike }));
	parts.push(t("{n} Game Changers", { n: b.gameChangers.length }));
	if (b.combosState === "unchecked") parts.push(t("combos not checked"));
	else if (clear.length === 0) parts.push(t("no two-card combos"));
	if (combos.length > 0) parts.push(`${t("Two-card combos")}: ${names(combos)}`);
	if (notMeant.length > 0)
		parts.push(t("has these two-card combos, not intended: {c}", { c: names(notMeant) }));
	if (b.massLandDenial.length > 0) parts.push(t("Mass land denial"));
	if (b.extraTurns.length > 1) parts.push(t("Extra turns"));
	if (r)
		parts.push(
			t("first opponent out: {a}, whole table: {b} (nobody in the way)", {
				a: turnText(t, r.clock.firstOut),
				b: turnText(t, r.clock.tableOut),
			}),
		);
	return parts.join(" · ");
}
