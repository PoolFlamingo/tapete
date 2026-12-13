import type { CSSProperties } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuLabel,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { type HandSort, useUi } from "@/stores/ui-store";

/** The criteria, in the order the menu shows them. */
const SORTS: HandSort[] = ["manual", "cost", "type", "colour", "name"];

/**
 * **"Sort hand"**: a small button over one's own hand. «As I drag them» leaves
 * the order the cards are dragged into; the others keep the hand sorted, also
 * what is drawn later. Remembered (`table.handSort`).
 */
export function HandSortMenu({ style }: { style: CSSProperties }) {
	const { t } = useLang();
	const sort = useUi((s) => s.table.handSort);
	const label: Record<HandSort, string> = {
		manual: t("As I drag them"),
		cost: t("By mana value"),
		type: t("By type"),
		colour: t("By colour"),
		name: t("By name"),
	};
	return (
		<DropdownMenu>
			<WithTooltip content={t("Sort hand")}>
				<DropdownMenuTrigger asChild>
					<button
						type="button"
						aria-label={t("Sort hand")}
						className="absolute flex size-6 items-center justify-center rounded-md bg-black/55 text-white/85 hover:bg-black/75 hover:text-white"
						style={style}
					>
						<Icon icon="lucide:arrow-down-wide-narrow" className="size-3.5" />
					</button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="end" className="z-[9000] w-56 text-xs">
				<DropdownMenuLabel className="text-xs">{t("Sort hand")}</DropdownMenuLabel>
				<DropdownMenuRadioGroup
					value={sort}
					onValueChange={(v) => useUi.getState().setTableSettings({ handSort: v as HandSort })}
				>
					{SORTS.map((s) => (
						<DropdownMenuRadioItem key={s} value={s}>
							{label[s]}
						</DropdownMenuRadioItem>
					))}
				</DropdownMenuRadioGroup>
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
