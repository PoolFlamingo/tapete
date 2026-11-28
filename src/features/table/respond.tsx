import { useMemo } from "react";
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
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, useTable } from "@/stores/table-store";
import { whoResponds } from "./privacy";
import { respondAs, returnToTurn } from "./viewing";

const STYLE = "h-7 gap-1 px-2 text-xs text-white hover:bg-white/10 hover:text-white";

/**
 * **Responding outside your turn** (a local multiplayer game, in the bar): on
 * someone else's turn, "Respond" switches to viewing as the responder, with
 * their hand covered until they uncover it; meanwhile, "Back to …" returns to
 * the turn player. Nothing in the game changes: it is only which player the
 * screen is viewing (the engine already lets you act with your own whenever you
 * want).
 */
export function RespondButton({
	compacto: compact = false,
	className,
}: {
	compacto?: boolean;
	/** In the mobile bar, its size (`MOBILE_BUTTON`): the touch minimum would make it taller. */
	className?: string;
}) {
	const { t } = useLang();
	// Upright, on mobile, the whole phrase does not fit in the bar: only the icon, and its name on holding.
	const propsFor = (text: string) => (compact ? { "aria-label": text } : {});
	const text = (phrase: string) => (compact ? null : phrase);
	const online = useNet((s) => s.papel !== null);
	const seats = useTable(useShallow((s) => s.asientos));
	const general = useTable((s) => s.general);
	const players = useTable((s) => s.jugadores);
	const viewing = useTable(boardOf);
	const active = general?.turno.activo;
	const who = useMemo(
		() => whoResponds({ asientos: seats, general, jugadores: players }),
		[seats, general, players],
	);
	if (online || seats.length < 2 || general?.mulligan != null || active === undefined) {
		return null;
	}
	if (viewing !== active) {
		const others = who.filter((j) => j !== viewing);
		if (others.length === 0) {
			return (
				<WithTooltip content={t("Back to the turn's player (Shift+R)")}>
					<Button
						size="sm"
						variant="secondary"
						className={cn("h-7 gap-1 px-2 text-xs", className)}
						onClick={() => void returnToTurn()}
						{...propsFor(t("Back to {nombre}", { nombre: players[active]?.nombre ?? "" }))}
					>
						<Icon icon="lucide:corner-up-left" className="size-3.5" />
						{text(t("Back to {nombre}", { nombre: players[active]?.nombre ?? "" }))}
					</Button>
				</WithTooltip>
			);
		}
		// With more than one responder: return to the turn or jump to another.
		return (
			<DropdownMenu>
				<WithTooltip content={t("Switch the responding player (Shift+R)")}>
					<DropdownMenuTrigger asChild>
						<Button
							size="sm"
							variant="secondary"
							className={cn("h-7 gap-1 px-2 text-xs", className)}
							{...propsFor(t("Responding as {nombre}", { nombre: players[viewing]?.nombre ?? "" }))}
						>
							<Icon icon="lucide:reply" className="size-3.5" />
							{text(t("Responding as {nombre}", { nombre: players[viewing]?.nombre ?? "" }))}
						</Button>
					</DropdownMenuTrigger>
				</WithTooltip>
				<DropdownMenuContent align="center" className="z-[9000] w-56">
					<DropdownMenuItem onSelect={() => void returnToTurn()}>
						<Icon icon="lucide:corner-up-left" className="size-3.5" />
						{t("Back to {nombre}", { nombre: players[active]?.nombre ?? "" })}
					</DropdownMenuItem>
					<DropdownMenuSeparator />
					<DropdownMenuLabel>{t("Respond as…")}</DropdownMenuLabel>
					{others.map((j) => (
						<PlayerItem key={j} id={j} />
					))}
				</DropdownMenuContent>
			</DropdownMenu>
		);
	}
	if (who.length === 0) return null;
	const [first] = who;
	if (who.length === 1 && first !== undefined) {
		return (
			<WithTooltip content={t("Respond from another player's board (Shift+R)")}>
				<Button
					size="sm"
					variant="ghost"
					className={cn(STYLE, className)}
					onClick={() => void respondAs(first)}
					{...propsFor(t("Respond as {nombre}", { nombre: players[first]?.nombre ?? "" }))}
				>
					<Icon icon="lucide:reply" className="size-3.5" />
					{text(t("Respond as {nombre}", { nombre: players[first]?.nombre ?? "" }))}
				</Button>
			</WithTooltip>
		);
	}
	return (
		<DropdownMenu>
			<WithTooltip content={t("Respond from another player's board (Shift+R)")}>
				<DropdownMenuTrigger asChild>
					<Button
						size="sm"
						variant="ghost"
						className={cn(STYLE, className)}
						{...propsFor(t("Respond"))}
					>
						<Icon icon="lucide:reply" className="size-3.5" />
						{text(t("Respond"))}
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="center" className="z-[9000] w-56">
				<DropdownMenuLabel>{t("Respond as…")}</DropdownMenuLabel>
				{who.map((j) => (
					<PlayerItem key={j} id={j} />
				))}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}

/** A menu entry: respond as this player, with the dot of their color. */
function PlayerItem({ id }: { id: PlayerId }) {
	const name = useTable((s) => s.jugadores[id]?.nombre ?? "");
	const color = useTable((s) => s.jugadores[id]?.color);
	return (
		<DropdownMenuItem onSelect={() => void respondAs(id)}>
			<span className="size-2 shrink-0 rounded-full" style={{ background: color }} />
			{name}
		</DropdownMenuItem>
	);
}
