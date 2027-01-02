import { toast } from "sonner";
import type { CardFilter } from "@/bindings/CardFilter";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import { markForTranslation, standaloneTranslation as t } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { NO_FILTER, NOTHING } from "./linked/logic";
import { reachNow } from "./linked/operations";

/**
 * **Choosing battlefield cards by what they are**: only the creatures, only the tokens, the ones
 * with a counter… on a whole battlefield or among the ones already chosen. Which cards they are is
 * said by the engine, with the same filter as for an effect: an animated land is a creature and a
 * face-down card has no type.
 */

/** A kind of card, as a row of a menu. */
export type Kind = { name: string; icon: string; filter: Partial<CardFilter> };

/** The kinds the cards name: «untap all creatures you control», «destroy all artifacts»… */
export const KINDS: Kind[] = [
	{
		name: markForTranslation("Creatures"),
		icon: "game-icons:wolf-head",
		filter: { types: ["Creature"] },
	},
	{
		name: markForTranslation("Artifacts"),
		icon: "game-icons:cog",
		filter: { types: ["Artifact"] },
	},
	{
		name: markForTranslation("Enchantments"),
		icon: "game-icons:magic-swirl",
		filter: { types: ["Enchantment"] },
	},
	{
		name: markForTranslation("Lands"),
		icon: "game-icons:island",
		filter: { types: ["Land"] },
	},
	{
		name: markForTranslation("Everything but lands"),
		icon: "lucide:layers",
		filter: { notTypes: ["Land"] },
	},
];

/** What they are or how they are, besides their type. */
export const STATES: Kind[] = [
	{
		name: markForTranslation("Tokens"),
		icon: "lucide:square-stack",
		filter: { token: true },
	},
	{
		name: markForTranslation("With a counter"),
		icon: "lucide:circle-plus",
		filter: { withCounter: true },
	},
	{
		name: markForTranslation("Untapped##cards"),
		icon: "lucide:rectangle-vertical",
		filter: { tapped: false },
	},
	{
		name: markForTranslation("Tapped##cards"),
		icon: "lucide:rectangle-horizontal",
		filter: { tapped: true },
	},
];

/** The cards of a player's battlefield that meet a filter; `null` if it could not be asked. */
export function cardsLike(player: PlayerId, filter: Partial<CardFilter>): Promise<CardId[] | null> {
	return reachNow(
		{
			source: null,
			// Something that any card can get: power and toughness would leave some out.
			gives: { ...NOTHING, noUntap: true },
			to: {
				type: "group",
				filter: { ...NO_FILTER, ...filter, whose: "mine", other: false },
				except: [],
			},
			lasts: { type: "manual" },
			condition: null,
			offer: null,
			snapshot: true,
		},
		player,
		null,
	);
}

/** Where they are looked for: everywhere, among the chosen ones, or to add them to those. */
export type SelectFrom = "all" | "among" | "add";

/** The selection that results from having found these cards. */
export function selectionWith(
	from: SelectFrom,
	selection: readonly CardId[],
	found: readonly CardId[],
): CardId[] {
	if (from === "among") return selection.filter((id) => found.includes(id));
	if (from === "add") return [...new Set([...selection, ...found])];
	return [...found];
}

/** Chooses the cards of that kind; with none, the selection stays and it is said. */
export async function selectKind(player: PlayerId, filter: Partial<CardFilter>, from: SelectFrom) {
	const found = await cardsLike(player, filter);
	const m = useTable.getState();
	const ids = selectionWith(from, m.selection, found ?? []);
	if (ids.length === 0) return void toast.info(t("There is no card like that now."));
	m.select(ids);
}

/** The cards with the same name on the same battlefield, itself included. */
export function sameName(
	cards: Record<CardId, CardView | undefined>,
	c: Pick<CardView, "zone" | "origin" | "faceDown">,
): CardId[] {
	const { zone, origin } = c;
	if (zone.type !== "owned" || !origin || c.faceDown) return [];
	return Object.values(cards).flatMap((o) =>
		o &&
		!o.faceDown &&
		o.origin?.name === origin.name &&
		o.zone.type === "owned" &&
		o.zone.zone === zone.zone &&
		o.zone.player === zone.player
			? [o.id]
			: [],
	);
}
