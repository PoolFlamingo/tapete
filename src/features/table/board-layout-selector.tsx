import { useShallow } from "zustand/react/shallow";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuLabel,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import {
	type BoardLayoutConfig,
	type BoardLayoutMode,
	boardLayoutFor,
	boardLayoutKey,
	boardOrder,
	MOBILE_BOARD_LAYOUT,
	modesFor,
	type StripSide,
} from "./board-layout";
import { moveBoard, tableKey, useBoardOrder, withCustomOrder } from "./board-order";
import { useMobileTable } from "./table-format";

const ICONS: Record<BoardLayoutMode, string> = {
	single: "lucide:square",
	split: "lucide:rows-2",
	focus: "lucide:panel-bottom",
	grid: "lucide:layout-grid",
	teams: "lucide:users",
	mobile: "lucide:smartphone",
};

/** The board layout that applies now and how to change it (remembered per number of players). */
export function useBoardLayout(): {
	n: number;
	withTeams: boolean;
	config: BoardLayoutConfig;
	change: (c: Partial<BoardLayoutConfig>) => void;
} {
	const mobile = useMobileTable();
	const n = useTable((s) => s.seats.length);
	const saved = useUi((s) => s.table.boardLayouts);
	const withTeams = useTable((s) => (s.general?.teams.length ?? 0) > 0);
	const spectator = useNet((s) => s.role === "spectator");
	// On mobile, always one board at a time; what is remembered is for desktop and tablet.
	const config = mobile ? MOBILE_BOARD_LAYOUT : boardLayoutFor(saved, n, withTeams, spectator);
	const change = (c: Partial<BoardLayoutConfig>) =>
		useUi.getState().setTableSettings({
			boardLayouts: {
				...useUi.getState().table.boardLayouts,
				[boardLayoutKey(n, spectator)]: { ...config, ...c },
			},
		});
	return { n, withTeams: withTeams, config, change: change };
}

/**
 * **How the table's boards are arranged** (a menu in the bar): a single board,
 * two side by side, one big with miniatures, all the same size or by teams.
 * With a single player it does not appear.
 */
export function BoardLayoutSelector({ className }: { className?: string }) {
	const { t } = useLang();
	const { n, withTeams, config, change } = useBoardLayout();
	if (n < 2) return null;
	const label: Record<BoardLayoutMode, string> = {
		single: t("A single board"),
		split: t("Two boards"),
		focus: t("One large, the rest as thumbnails"),
		grid: t("All the same size"),
		teams: t("By teams"),
		mobile: t("A single board"),
	};
	const icon = ICONS[config.mode];
	return (
		<DropdownMenu>
			<WithTooltip content={t("Board layout")}>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Board layout")}
						className={className}
					>
						<Icon icon={icon} className="size-4" />
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="center" className="z-[9000] w-72">
				<DropdownMenuLabel>{t("Board layout")}</DropdownMenuLabel>
				<DropdownMenuRadioGroup
					value={config.mode}
					onValueChange={(v) => change({ mode: v as BoardLayoutMode })}
				>
					{modesFor(n, withTeams).map((m) => (
						<DropdownMenuRadioItem key={m} value={m}>
							{label[m]}
						</DropdownMenuRadioItem>
					))}
				</DropdownMenuRadioGroup>
				{config.mode === "focus" && (
					<>
						<DropdownMenuSeparator />
						<DropdownMenuLabel>{t("Thumbnail strip")}</DropdownMenuLabel>
						<DropdownMenuRadioGroup
							value={config.strip}
							onValueChange={(v) => change({ strip: v as StripSide })}
						>
							<DropdownMenuRadioItem value="top">{t("Top")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="right">{t("On the right")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="bottom">{t("Bottom")}</DropdownMenuRadioItem>
						</DropdownMenuRadioGroup>
					</>
				)}
				{config.mode === "split" && (
					<>
						<DropdownMenuSeparator />
						<DropdownMenuRadioGroup
							value={config.vertical ? "side" : "stacked"}
							onValueChange={(v) => change({ vertical: v === "side" })}
						>
							<DropdownMenuRadioItem value="side">{t("Side by side")}</DropdownMenuRadioItem>
							<DropdownMenuRadioItem value="stacked">
								{t("One above the other")}
							</DropdownMenuRadioItem>
						</DropdownMenuRadioGroup>
					</>
				)}
				{config.mode !== "single" && config.mode !== "mobile" && <BoardOrderSection />}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}

/**
 * **The order of the boards**: each player with «earlier» and «later» (split,
 * grid, the thumbnail strip). Screen only and for this table; «Reset order»
 * goes back to the factory one (one's own first online).
 */
function BoardOrderSection() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	const realMe = useTable((s) => s.me);
	const online = useNet((s) => s.role !== null);
	const key = tableKey(seats);
	const custom = useBoardOrder((s) => s.orders[key]);
	const order = withCustomOrder(boardOrder(seats, realMe, !online), custom);
	const move = (id: PlayerId, delta: -1 | 1) =>
		useBoardOrder.getState().set(key, moveBoard(order, id, delta));
	return (
		<>
			<DropdownMenuSeparator />
			<DropdownMenuLabel>{t("Order of the boards")}</DropdownMenuLabel>
			{order.map((id, i) => (
				<div key={id} className="flex items-center gap-1.5 px-2 py-0.5 text-xs">
					<span
						className="size-2.5 shrink-0 rounded-full"
						style={{ background: players[id]?.color }}
					/>
					<span className="min-w-0 flex-1 truncate">{players[id]?.name ?? "?"}</span>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Move {name} earlier", { name: players[id]?.name ?? "" })}
						disabled={i === 0}
						onClick={() => move(id, -1)}
					>
						<Icon icon="lucide:arrow-up" className="size-3.5" />
					</Button>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Move {name} later", { name: players[id]?.name ?? "" })}
						disabled={i === order.length - 1}
						onClick={() => move(id, 1)}
					>
						<Icon icon="lucide:arrow-down" className="size-3.5" />
					</Button>
				</div>
			))}
			{custom && (
				<DropdownMenuItem onSelect={() => useBoardOrder.getState().set(key, null)}>
					<Icon icon="lucide:rotate-ccw" />
					{t("Reset order")}
				</DropdownMenuItem>
			)}
		</>
	);
}
