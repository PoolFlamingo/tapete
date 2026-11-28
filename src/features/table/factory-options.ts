import type { DeckKind } from "@/bindings/DeckKind";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import type { Options } from "@/bindings/Options";
import type { TeamMode } from "@/bindings/TeamMode";

/** The factory values of a format (the same as Rust's `Options::factory_default`). */
export function factoryOptions(format: Format, players: number, teams?: TeamMode): Options {
	return {
		startingLife: teams?.type === "twoHeadedGiant" ? 30 : format === "commander" ? 40 : 20,
		startingHand: 7,
		mulligan: format === "commander" ? "londonFirstFree" : "london",
		firstPlayerSkipsDraw: players <= 2,
		assists: {
			drawAtStart: true,
			untapAtStart: true,
			automaticTax: true,
			countersOnEnter: true,
			warnZeroLife: true,
		},
		poisonLimit: 10,
		commanderDamageLimit: 21,
		everyoneTouchesEverything: false,
		othersBattlefieldProtected: false,
	};
}

/**
 * The factory format for a deck: the one chosen by hand (`manual`, which
 * `DeckDetails.kind` already carries too) rules; otherwise, Commander if it has
 * a game list with a commander, which says so beyond doubt even if the deck goes
 * well past 100 with alternatives; otherwise, the one Rust deduces from its
 * cards.
 */
export function deckFormat(
	kind: DeckKind,
	lists: GameList[] | null,
	manual: DeckKind | null = null,
): Format {
	if (manual) kind = manual;
	else if (lists?.some((l) => l.commanders.length > 0)) return "commander";
	return kind === "commander" ? "commander" : kind === "limited" ? "limited" : "constructed";
}
