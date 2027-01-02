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
import * as op from "../operations";
import { cardsLike, KINDS } from "../selecting";
import { shortcutKeyFor } from "../shortcuts";
import { useCreatureTypes } from "./select-menu";

const NOTHING_TAPPED = markForTranslation("There is nothing of that tapped.");

/**
 * Untaps the tapped ones of a kind on a player's battlefield. The engine says which they are, as
 * for an effect: an animated land is a creature and a face-down card has no type. 🛑 It is not the
 * untap step: what «doesn't untap» does untap with this, as with the card that says it.
 */
async function untapKind(player: PlayerId, filter: Partial<CardFilter>) {
	const cards = (await cardsLike(player, { ...filter, tapped: true })) ?? [];
	if (cards.length === 0) {
		return void toast.info(standaloneTranslation(NOTHING_TAPPED));
	}
	void op.performFor(player, { type: "tap", cards, tapped: false });
}

/** «Untap…»: by kind, by a creature type in play, or everything. */
export function UntapSubmenu({ player }: { player: PlayerId }) {
	const { t } = useLang();
	const types = useCreatureTypes(player);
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
				{types.map((k) => (
					<ContextMenuItem key={k.name} onSelect={() => void untapKind(player, k.filter)}>
						<Icon icon={k.icon} />
						{k.name}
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
