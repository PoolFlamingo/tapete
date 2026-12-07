import type { ScreenZone } from "./board-layout";

/**
 * The icon of each zone of the board. A text label ("Library", "Graveyard") did not
 * fit in the zones of a 2×2 table or of a phone and, in languages with long
 * words, the neighbors ended up overlapping: the zone is told apart by its icon and
 * its number, and the name goes in a tooltip (mouse) or in the accessible label.
 *
 * The ids are written out in full so that `pnpm icons` bundles them.
 */
export const ZONE_ICONS: Record<ScreenZone, string> = {
	library: "game-icons:bookshelf",
	graveyard: "game-icons:tombstone",
	exile: "game-icons:magic-portal",
	command: "game-icons:crown",
	sideboard: "game-icons:card-exchange",
};

/** A zone at least this wide (px) can afford its name next to the icon. */
export const ZONE_NAME_MIN_WIDTH = 96;

/**
 * The hollow of a zone on the board: a fine seam and a sunken inner shadow, like a mark printed on
 * the cloth (before, a dashed border that looked like a box). It reads on a light and on a dark
 * playmat because the shadow is black and the seam white, both translucent.
 */
export const ZONE_SLOT =
	"relative w-full flex-1 rounded-card border border-white/20 bg-black/25 shadow-[inset_0_2px_7px_rgba(0,0,0,0.45)]";
