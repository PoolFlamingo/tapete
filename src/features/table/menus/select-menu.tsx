import { type ReactNode, useEffect, useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	ContextMenuItem,
	ContextMenuLabel,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
} from "@/components/ui/context-menu";
import { useTable } from "@/stores/table-store";
import { isOnBattlefield, subtypesInPlay } from "../linked/logic";
import { loadSubtypes, typeName, useSubtypes } from "../linked/names";
import { useScreen } from "../screen";
import { KINDS, type Kind, STATES, sameName, selectKind } from "../selecting";
import { shortcutKeyFor } from "../shortcuts";

const onBattlefield = <T extends CardView | undefined>(cards: Record<number, T>) =>
	Object.fromEntries(Object.entries(cards).filter(([, c]) => isOnBattlefield(c)));

/** The creature types of a battlefield, named in the interface language. */
export function useCreatureTypes(player: PlayerId): Kind[] {
	const { t, lang } = useLang();
	const cards = useTable((s) => s.cards);
	const names = useSubtypes((s) => s.names);
	useEffect(() => void loadSubtypes(lang), [lang]);
	return useMemo(
		() =>
			subtypesInPlay(onBattlefield(cards), player)
				.slice(0, 5)
				.map((type) => ({
					name: typeName(type, t),
					icon: "lucide:tag",
					filter: { types: ["Creature", type] },
				})),
		[cards, player, names, t],
	);
}

/**
 * «Select…»: only the creatures, the artifacts, the tokens… of a battlefield, or any other
 * criterion in its dialog. With `among`, only the ones already chosen that are like that.
 */
export function SelectSubmenu({
	player,
	among = false,
	children,
}: {
	player: PlayerId;
	among?: boolean;
	children?: ReactNode;
}) {
	const { t } = useLang();
	const types = useCreatureTypes(player);
	const from = among ? "among" : "all";
	const row = (k: Kind, name: string) => (
		<ContextMenuItem key={k.name} onSelect={() => void selectKind(player, k.filter, from)}>
			<Icon icon={k.icon} />
			{name}
		</ContextMenuItem>
	);
	const allKey = shortcutKeyFor("table", "Select the whole battlefield");
	const moreKey = shortcutKeyFor("table", "Select by criteria");
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:mouse-pointer-click" />
				{t("Select…##cards")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-64 text-xs">
				{!among && (
					<>
						<ContextMenuItem
							onSelect={() => {
								const m = useTable.getState();
								m.select(m.zones[`${player}:battlefield`]?.cards ?? []);
							}}
						>
							<Icon icon="lucide:mouse-pointer-click" />
							{t("Select all##everything")}
							{allKey && <ContextMenuShortcut>{allKey}</ContextMenuShortcut>}
						</ContextMenuItem>
						<ContextMenuSeparator />
					</>
				)}
				{among && (
					<>
						{children}
						{children && <ContextMenuSeparator />}
						<ContextMenuLabel className="text-xs">{t("Keep selected only")}</ContextMenuLabel>
					</>
				)}
				{KINDS.map((k) => row(k, t(k.name)))}
				<ContextMenuSeparator />
				{STATES.map((k) => row(k, t(k.name)))}
				{types.length > 0 && <ContextMenuSeparator />}
				{types.map((k) => row(k, k.name))}
				<ContextMenuSeparator />
				<ContextMenuItem
					onSelect={() => useScreen.getState().open({ kind: "select", player, among })}
				>
					<Icon icon="lucide:sliders-horizontal" />
					{t("Other criteria…")}
					{!among && moreKey && <ContextMenuShortcut>{moreKey}</ContextMenuShortcut>}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/**
 * From a card: the ones with its name and, with several chosen, which of them stay so. A single
 * row of the menu, which is long already.
 */
export function CardSelectItems({ c, several }: { c: CardView; several: boolean }) {
	const { t } = useLang();
	const alike = useTable(useShallow((s) => sameName(s.cards, c)));
	const sameOnes = alike.length > 1 && (
		<ContextMenuItem onSelect={() => useTable.getState().select(alike)}>
			<Icon icon="lucide:mouse-pointer-click" />
			{t("Select all with this name")}
		</ContextMenuItem>
	);
	if (several && c.zone.type === "owned") {
		return (
			<SelectSubmenu player={c.zone.player} among>
				{sameOnes}
			</SelectSubmenu>
		);
	}
	return sameOnes;
}
