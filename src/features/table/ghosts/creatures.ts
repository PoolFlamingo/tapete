import type { CardView } from "@/bindings/CardView";
import { markForTranslation } from "@/components/language-provider";
import { FIRST_GHOST_SEAT } from "./logic";

/**
 * **The creatures of the ghosts that fight** (`table_engine::ghosts::creatures`, whose catalogue
 * has the same names): each one is called like its creature type. They have no image: the app
 * paints them (`ghost-face.tsx`) with the icon of its type.
 */
const CREATURES: Record<string, { name: string; icon: string }> = {
	Elf: { name: markForTranslation("Elf##creature"), icon: "game-icons:woman-elf-face" },
	Myr: { name: markForTranslation("Myr##creature"), icon: "game-icons:vintage-robot" },
	Druid: { name: markForTranslation("Druid##creature"), icon: "game-icons:oak-leaf" },
	Soldier: { name: markForTranslation("Soldier##creature"), icon: "game-icons:swordman" },
	Faerie: { name: markForTranslation("Faerie##creature"), icon: "game-icons:fairy" },
	Rat: { name: markForTranslation("Rat##creature"), icon: "game-icons:rat" },
	Bear: { name: markForTranslation("Bear##creature"), icon: "game-icons:bear-head" },
	Knight: { name: markForTranslation("Knight##creature"), icon: "game-icons:mounted-knight" },
	Cleric: { name: markForTranslation("Cleric##creature"), icon: "game-icons:prayer" },
	Goblin: { name: markForTranslation("Goblin##creature"), icon: "game-icons:goblin-head" },
	Merfolk: { name: markForTranslation("Merfolk##creature"), icon: "game-icons:mermaid" },
	Wolf: { name: markForTranslation("Wolf##creature"), icon: "game-icons:wolf-head" },
	Spirit: { name: markForTranslation("Spirit##creature"), icon: "game-icons:floating-ghost" },
	Vampire: { name: markForTranslation("Vampire##creature"), icon: "game-icons:vampire-dracula" },
	Spider: { name: markForTranslation("Spider##creature"), icon: "game-icons:spider-alt" },
	Pirate: { name: markForTranslation("Pirate##creature"), icon: "game-icons:pirate-captain" },
	Samurai: { name: markForTranslation("Samurai##creature"), icon: "game-icons:samurai-helmet" },
	Griffin: { name: markForTranslation("Griffin##creature"), icon: "game-icons:griffin-symbol" },
	Ogre: { name: markForTranslation("Ogre##creature"), icon: "game-icons:ogre" },
	Boar: { name: markForTranslation("Boar##creature"), icon: "game-icons:boar" },
	Assassin: { name: markForTranslation("Assassin##creature"), icon: "game-icons:hooded-assassin" },
	Elephant: { name: markForTranslation("Elephant##creature"), icon: "game-icons:elephant" },
	Angel: { name: markForTranslation("Angel##creature"), icon: "game-icons:angel-outfit" },
	Troll: { name: markForTranslation("Troll##creature"), icon: "game-icons:troll" },
	Demon: { name: markForTranslation("Demon##creature"), icon: "game-icons:daemon-skull" },
	Golem: { name: markForTranslation("Golem##creature"), icon: "game-icons:rock-golem" },
	Dragon: { name: markForTranslation("Dragon##creature"), icon: "game-icons:dragon-head" },
	Beast: { name: markForTranslation("Beast##creature"), icon: "game-icons:beast-eye" },
	Giant: { name: markForTranslation("Giant##creature"), icon: "game-icons:giant" },
	Wurm: { name: markForTranslation("Wurm##creature"), icon: "game-icons:worm-mouth" },
	Leviathan: { name: markForTranslation("Leviathan##creature"), icon: "game-icons:sea-serpent" },
	Hydra: { name: markForTranslation("Hydra##creature"), icon: "game-icons:hydra" },
};

/** The names of the catalogue, to check them against the engine's. */
export const CREATURE_NAMES = Object.keys(CREATURES);

type T = (source: string) => string;

/** A creature of the catalogue in the interface language (one from another version, as it comes). */
export function creatureName(name: string, t: T): string {
	const c = CREATURES[name];
	return c ? t(c.name) : name;
}

/** Whether it is a creature that a ghost played: whoever controls it now, it is painted by the app. */
export function isGhostCreature(c: Pick<CardView, "owner" | "origin" | "isToken">): boolean {
	return c.owner >= FIRST_GHOST_SEAT && c.origin?.faces[0]?.type === "generic";
}

/** The icon of its type; its type line says which, because its name is already translated. */
export function creatureIcon(kind: string | null | undefined): string {
	const type = kind?.split("—")[1]?.trim() ?? "";
	return CREATURES[type]?.icon ?? "game-icons:ghost";
}

/**
 * The card with its name in the interface language: the whole screen (log, combat, notices) reads
 * `origin.name`. The same card if there is nothing to change.
 */
export function withCreatureName(c: CardView, t: T): CardView {
	if (!c.origin || !isGhostCreature(c)) return c;
	const name = creatureName(c.origin.name, t);
	return name === c.origin.name ? c : { ...c, origin: { ...c.origin, name } };
}
