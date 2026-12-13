import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	ContextMenuItem,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
} from "@/components/ui/context-menu";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuLabel,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { mayEndControl } from "./turn-control-logic";

const ICON = "game-icons:brain-tentacle";

/**
 * **"Control their turn"** in a player's menu (Mindslaver, Emrakul, the Promised
 * End): their next turn or, if it is theirs now, this one. Not for yourself nor
 * for whoever is out.
 */
export function ControlTurnItems({ player }: { player: PlayerId }) {
	const { t } = useLang();
	const me = useTable((s) => s.me);
	const out = useTable((s) => s.players[player]?.eliminated != null);
	const theirsNow = useTable(
		(s) =>
			s.general?.turn.active === player &&
			s.general.turn.controller == null &&
			s.general.mulligan == null,
	);
	if (me === null || me === player || out) return null;
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon={ICON} />
				{t("Control their turn")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-60 text-xs">
				<ContextMenuItem
					onSelect={() => perform({ type: "controlTurn", player: player, mode: "next" })}
				>
					{t("Their next turn (Mindslaver, Emrakul)")}
				</ContextMenuItem>
				{theirsNow && (
					<ContextMenuItem
						onSelect={() => perform({ type: "controlTurn", player: player, mode: "current" })}
					>
						{t("This turn, which is theirs")}
					</ContextMenuItem>
				)}
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/**
 * **Who controls whose turn**, in the table bar: while a turn is controlled (and
 * when one is promised), a chip; its menu takes the controller to that board,
 * where they play as that player, and ends the control (the player, the
 * controller or, at a local table, anyone).
 */
export function TurnControlChip({ compact = false }: { compact?: boolean }) {
	const { t } = useLang();
	const me = useTable((s) => s.me);
	const turn = useTable((s) => s.general?.turn);
	const players = useTable((s) => s.players);
	const options = useTable((s) => s.options);
	const board = useTable(boardOf);
	const watching = useNet((s) => s.role === "spectator");
	// Online the controller looks at their board to play it; at a local table, whoever is viewed plays.
	const online = useNet((s) => s.role !== null);
	if (!turn) return null;
	const pending = turn.nextControllers ?? [];
	const current = turn.controller ?? null;
	if (current === null && pending.length === 0) return null;
	const name = (id: PlayerId) => players[id]?.name ?? "?";
	const sentence = (player: PlayerId, controller: PlayerId, next: boolean) => {
		if (controller === me)
			return next
				? t("You will control {player}'s next turn", { player: name(player) })
				: t("You control {player}'s turn", { player: name(player) });
		if (player === me)
			return next
				? t("{who} will control your next turn", { who: name(controller) })
				: t("{who} controls your turn", { who: name(controller) });
		return next
			? t("{who} will control {player}'s next turn", {
					who: name(controller),
					player: name(player),
				})
			: t("{who} controls {player}'s turn", { who: name(controller), player: name(player) });
	};
	const end = (player: PlayerId) => perform({ type: "controlTurn", player: player, mode: "end" });
	const may = (player: PlayerId, controller: PlayerId) =>
		!watching && mayEndControl({ me, options }, player, controller);
	const mine = current !== null && current === me;
	return (
		<DropdownMenu>
			<DropdownMenuTrigger asChild>
				<button
					type="button"
					aria-label={t("Turn control")}
					className={cn(
						"flex min-w-0 items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] font-medium",
						current !== null ? "bg-violet-600 text-white" : "bg-violet-600/25 text-violet-100",
					)}
				>
					<Icon icon={ICON} className="size-3.5 shrink-0" />
					{!compact && (
						<span className="truncate">
							{current !== null
								? sentence(turn.active, current, false)
								: sentence(pending[0][0], pending[0][1], true)}
						</span>
					)}
				</button>
			</DropdownMenuTrigger>
			<DropdownMenuContent align="center" className="z-[9000] w-72 text-xs">
				{current !== null && (
					<>
						<DropdownMenuLabel className="text-xs">
							{sentence(turn.active, current, false)}
						</DropdownMenuLabel>
						{mine && online && board !== turn.active && (
							<DropdownMenuItem onSelect={() => useTable.getState().look(turn.active)}>
								<Icon icon="lucide:eye" />
								{t("Go to their board to play it")}
							</DropdownMenuItem>
						)}
						{may(turn.active, current) && (
							<DropdownMenuItem onSelect={() => void end(turn.active)}>
								<Icon icon="lucide:x" />
								{t("End the control")}
							</DropdownMenuItem>
						)}
					</>
				)}
				{pending.map(([player, controller]) => (
					<div key={player}>
						<DropdownMenuSeparator />
						<DropdownMenuLabel className="text-xs">
							{sentence(player, controller, true)}
						</DropdownMenuLabel>
						{may(player, controller) && (
							<DropdownMenuItem onSelect={() => void end(player)}>
								<Icon icon="lucide:x" />
								{t("Cancel")}
							</DropdownMenuItem>
						)}
					</div>
				))}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
