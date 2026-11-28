import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { type CommanderInfo, commandersOf, safeDelta, taxOf } from "../commander-damage";
import { useScreen } from "../screen";

const close = () => useScreen.getState().abrir(null);

/**
 * **The commander damage table**: who has taken how much from each commander on
 * the table (the rows are the players and the columns, the commanders), and
 * under each commander the number of times it has been cast and its tax. It is
 * only bookkeeping: the engine lowers life with each point.
 */
export function CommanderDamageDialog() {
	const { t } = useLang();
	const cards = useTable((s) => s.cartas);
	// `commandersOf` makes new objects: computed apart from the selector.
	const commanders = useMemo(() => commandersOf(cards), [cards]);
	const seats = useTable(useShallow((s) => s.asientos));
	const limit = useTable((s) => s.opciones?.limiteComandante ?? 21);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-4xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Commander damage")}</DialogTitle>
					<DialogDescription>
						{t(
							"How much each player has taken from each commander. At {limite} or more from a single one, they're out.",
							{ limite: limit },
						)}
					</DialogDescription>
				</DialogHeader>
				{commanders.length === 0 ? (
					<p className="p-2.5 text-center text-xs text-muted-foreground">
						{t("There are no commanders on the table.")}
					</p>
				) : (
					<ScrollArea className="max-h-[60vh]">
						<table
							className="w-full table-fixed border-separate border-spacing-1 text-xs"
							style={{ minWidth: 112 + commanders.length * 132 }}
						>
							<thead>
								<tr>
									<th className="w-28 text-left font-medium text-muted-foreground">
										{t("Player")}
									</th>
									{commanders.map((c) => (
										<CommanderHeading key={c.id} c={c} />
									))}
								</tr>
							</thead>
							<tbody>
								{seats.map((j) => (
									<PlayerRow key={j} jugador={j} comandantes={commanders} limite={limit} />
								))}
							</tbody>
						</table>
					</ScrollArea>
				)}
			</AdaptiveDialog>
		</Dialog>
	);
}

function PlayerDot({ jugador: player }: { jugador: PlayerId }) {
	const color = useTable((s) => s.jugadores[player]?.color ?? "transparent");
	return <span className="size-2 shrink-0 rounded-full" style={{ background: color }} />;
}

function CommanderHeading({ c }: { c: CommanderInfo }) {
	const { t } = useLang();
	const castCount = useTable((s) => s.jugadores[c.dueno]?.lanzamientos[c.id] ?? 0);
	const tax = useTable((s) => taxOf(s.jugadores[c.dueno], c.id));
	return (
		<th className="rounded-md border bg-card/50 p-1.5 align-top font-normal">
			<div className="flex items-center gap-1 font-medium">
				<PlayerDot jugador={c.dueno} />
				<span className="truncate">{c.nombre}</span>
			</div>
			<div className="mt-1 flex items-center justify-between gap-1 text-[10px] text-muted-foreground">
				<span>{t("Tax: {coste}", { coste: tax })}</span>
				<span className="flex items-center gap-0.5">
					<StepButton
						etiqueta={t("One less time")}
						disabled={castCount === 0}
						onClick={() => void perform({ que: "lanzamientos", comandante: c.id, delta: -1 })}
					>
						<Icon icon="lucide:minus" className="size-3" />
					</StepButton>
					<b className="min-w-3 text-center tabular-nums">{castCount}</b>
					<StepButton
						etiqueta={t("One more time")}
						onClick={() => void perform({ que: "lanzamientos", comandante: c.id, delta: 1 })}
					>
						<Icon icon="lucide:plus" className="size-3" />
					</StepButton>
				</span>
			</div>
		</th>
	);
}

function PlayerRow({
	jugador: player,
	comandantes: commanders,
	limite: limit,
}: {
	jugador: PlayerId;
	comandantes: CommanderInfo[];
	limite: number;
}) {
	const name = useTable((s) => s.jugadores[player]?.nombre ?? "");
	const out = useTable((s) => s.jugadores[player]?.eliminado != null);
	return (
		<tr className={cn(out && "opacity-50")}>
			<th className="rounded-md border bg-card/50 p-1.5 text-left font-medium">
				<span className="flex items-center gap-1">
					<PlayerDot jugador={player} />
					<span className="truncate">{name}</span>
				</span>
			</th>
			{commanders.map((c) => (
				<DamageCell key={c.id} jugador={player} comandante={c} limite={limit} />
			))}
		</tr>
	);
}

function DamageCell({
	jugador: player,
	comandante: commander,
	limite: limit,
}: {
	jugador: PlayerId;
	comandante: CommanderInfo;
	limite: number;
}) {
	const { t } = useLang();
	const damage = useTable((s) => s.jugadores[player]?.danoComandante[commander.id] ?? 0);
	const name = useTable((s) => s.jugadores[player]?.nombre ?? "");
	// A commander does not deal commander damage to its owner: the cell is disabled
	// (you can only remove what was already there, in case too much was noted).
	const own = commander.dueno === player;
	const handleMove = (delta: number) =>
		void perform({
			que: "danoComandante",
			jugador: player,
			comandante: commander.id as CardId,
			delta: safeDelta(damage, delta),
		});
	return (
		<td
			className={cn(
				"rounded-md border p-1 text-center",
				own && "bg-muted/30 text-muted-foreground",
				damage >= limit && "border-rose-500 bg-rose-500/15 text-rose-400",
			)}
		>
			<span className="flex items-center justify-center gap-1">
				<StepButton
					etiqueta={t("Remove {comandante} damage from {jugador}", {
						comandante: commander.nombre,
						jugador: name,
					})}
					disabled={damage === 0}
					onClick={() => handleMove(-1)}
				>
					<Icon icon="lucide:minus" className="size-3" />
				</StepButton>
				<b className="min-w-5 text-sm tabular-nums">{damage}</b>
				<StepButton
					etiqueta={t("Deal {comandante} damage to {jugador}", {
						comandante: commander.nombre,
						jugador: name,
					})}
					disabled={own}
					onClick={() => handleMove(1)}
				>
					<Icon icon="lucide:plus" className="size-3" />
				</StepButton>
			</span>
		</td>
	);
}

function StepButton({
	etiqueta: label,
	disabled,
	onClick,
	children,
}: {
	etiqueta: string;
	disabled?: boolean;
	onClick: () => void;
	children: React.ReactNode;
}) {
	return (
		<button
			type="button"
			aria-label={label}
			disabled={disabled}
			onClick={onClick}
			className="flex size-5 items-center justify-center rounded-full border bg-background/50 hover:bg-accent disabled:opacity-30"
		>
			{children}
		</button>
	);
}
