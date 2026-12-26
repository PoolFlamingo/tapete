import { useMemo } from "react";
import { toast } from "sonner";
import type { CardFilter } from "@/bindings/CardFilter";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { markForTranslation, standaloneTranslation, useLang } from "@/components/language-provider";
import {
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
} from "@/components/ui/context-menu";
import { useTable } from "@/stores/table-store";
import { NO_FILTER, NOTHING, subtypesInPlay } from "../linked/logic";
import { typeName } from "../linked/names";
import { reachOf } from "../linked/operations";
import * as op from "../operations";
import { shortcutKeyFor } from "../shortcuts";

const NOTHING_TAPPED = markForTranslation("There is nothing of that tapped.");

/** The kinds the cards name: «untap all creatures you control», «untap all artifacts…». */
const KINDS: { name: string; icon: string; filter: Partial<CardFilter> }[] = [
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

/**
 * Untaps the tapped ones of a kind on a player's battlefield. The engine says which they are, as
 * for an effect: an animated land is a creature and a face-down card has no type. 🛑 It is not the
 * untap step: what «doesn't untap» does untap with this, as with the card that says it.
 */
async function untapKind(player: PlayerId, filter: Partial<CardFilter>) {
	const cards = await reachOf(
		{
			source: null,
			gives: { ...NOTHING, noUntap: true },
			to: { type: "group", filter: { ...NO_FILTER, ...filter, tapped: true }, except: [] },
			lasts: { type: "manual" },
			condition: null,
			offer: null,
			snapshot: true,
		},
		player,
	);
	if (cards.length === 0) {
		return void toast.info(standaloneTranslation(NOTHING_TAPPED));
	}
	void op.performFor(player, { type: "tap", cards, tapped: false });
}

/** «Untap…»: by kind, by a creature type in play, or everything. */
export function UntapSubmenu({ player }: { player: PlayerId }) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const types = useMemo(() => subtypesInPlay(cards, player).slice(0, 5), [cards, player]);
	const keyName = shortcutKeyFor("table", "Untap all");
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:rotate-ccw" />
				{t("Untap…")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-56 text-xs">
				{KINDS.map((k) => (
					<ContextMenuItem key={k.name} onSelect={() => void untapKind(player, k.filter)}>
						<Icon icon={k.icon} />
						{t(k.name)}
					</ContextMenuItem>
				))}
				{types.length > 0 && <ContextMenuSeparator />}
				{types.map((type) => (
					<ContextMenuItem
						key={type}
						onSelect={() => void untapKind(player, { types: ["Creature", type] })}
					>
						<Icon icon="lucide:tag" />
						{typeName(type, t)}
					</ContextMenuItem>
				))}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.untapAll(player)}>
					<Icon icon="lucide:rotate-ccw" />
					{t("Untap all")}
					{keyName && <ContextMenuShortcut>{keyName}</ContextMenuShortcut>}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}
