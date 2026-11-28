import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { DeckHistory } from "@/bindings/DeckHistory";
import type { GameRow } from "@/bindings/GameRow";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { LoadState } from "@/components/load-state";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { WIN_METHODS } from "@/features/table/dialogs/finish";
import { formatDuration } from "@/features/table/game-end-logic";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useDateFormat } from "./parts";

/** The win percentage, rounded (0 if there are no games). */
export function winRate(games: number, wins: number): number {
	return games === 0 ? 0 : Math.round((wins / games) * 100);
}

/**
 * **A deck's games** (“Games” tab of its properties): how many have been played, how many it won
 * and the list, from newest to oldest. They are requested from Rust apart from the deck details:
 * playing does not change the deck's date, and the details cache would not find out.
 */
export function DeckGames({
	deckId,
	onVerRepeticion: onViewReplay,
}: {
	deckId: string;
	onVerRepeticion?: (id: string) => void;
}) {
	const { t, mensaje: message } = useLang();
	const formatDate = useDateFormat();
	const [h, setH] = useState<DeckHistory | null>(null);
	const [remove, setToRemove] = useState<string | null>(null);

	const [error, setError] = useState<unknown>(null);
	const hasList = useRef(false);
	hasList.current = h !== null;
	const load = useCallback(() => {
		setError(null);
		call("deck_games", { deck: deckId })
			.then(setH)
			.catch((e) => {
				// With nothing loaded, the error goes in its place (with “Retry”); if there was already a
				// list, it stays and a notice is shown.
				setError(e);
				if (hasList.current) toast.error(message(e));
			});
	}, [deckId, message]);
	useEffect(() => {
		setH(null);
		load();
	}, [load]);

	if (h === null) return <LoadState error={error} onReintentar={load} className="h-40" />;
	if (h.partidas === 0) {
		return (
			<p className="rounded-lg border p-6 text-center text-xs text-muted-foreground">
				{t("You haven't finished any game with this deck yet.")}
			</p>
		);
	}
	return (
		<div className="flex flex-col gap-2">
			<p className="text-xs tabular-nums">
				{t("Games: {partidas} · Wins: {victorias} ({porcentaje}%)", {
					partidas: h.partidas,
					victorias: h.victorias,
					porcentaje: winRate(h.partidas, h.victorias),
				})}
			</p>
			<ScrollArea className="rounded-lg border" viewportClassName="max-h-72">
				<div className="flex flex-col divide-y">
					{h.filas.map((f) => (
						<GameEntry
							key={f.id}
							fila={f}
							deckId={deckId}
							fecha={formatDate(f.terminada)}
							onBorrar={() => setToRemove(f.id)}
							onVerRepeticion={onViewReplay}
						/>
					))}
				</div>
			</ScrollArea>
			<ConfirmDialog
				abierto={remove !== null}
				onCerrar={() => setToRemove(null)}
				titulo={t("Delete this game from the history?")}
				descripcion={t("Its replay is deleted too.")}
				accion={t("Delete")}
				destructiva
				onConfirmar={async () => {
					if (remove === null) return;
					try {
						await call("game_delete", { id: remove });
						load();
					} catch (e) {
						toast.error(message(e));
					}
				}}
			/>
		</div>
	);
}

function GameEntry({
	fila: row,
	deckId,
	fecha: formatDate,
	onBorrar: onRemove,
	onVerRepeticion: onViewReplay,
}: {
	fila: GameRow;
	deckId: string;
	fecha: string;
	onBorrar: () => void;
	onVerRepeticion?: (id: string) => void;
}) {
	const { t } = useLang();
	// The one counted is the first seat with this deck: in a local game with the same deck in several
	// seats, the others are opponents.
	const mine = row.jugadores.findIndex((j) => j.deckId === deckId);
	const opponents = row.jugadores.filter((_, i) => i !== mine).map((j) => j.nombre);
	const winMethod = WIN_METHODS.find((c) => c.valor === row.como)?.nombre;
	return (
		<div className="flex items-center gap-2 p-2 text-xs">
			<span
				className={cn(
					"flex w-20 shrink-0 items-center gap-1 font-medium",
					row.gano ? "text-primary" : "text-muted-foreground",
				)}
			>
				{row.gano && <Icon icon="lucide:trophy" className="size-3.5" />}
				{row.gano ? t("Win") : t("Place {puesto}", { puesto: row.puesto })}
			</span>
			<span className="flex min-w-0 flex-1 flex-col">
				<span className="truncate">
					{opponents.length === 0
						? t("Solo##mode")
						: t("With {rivales}", { rivales: opponents.join(", ") })}
				</span>
				<span className="truncate text-[11px] text-muted-foreground">
					{[
						formatDate,
						winMethod ? t(winMethod) : null,
						t("Rounds: {rondas} · Duration: {duracion}", {
							rondas: row.rondas,
							duracion: formatDuration(row.duracionMs),
						}),
					]
						.filter(Boolean)
						.join(" · ")}
				</span>
			</span>
			{row.repetible && onViewReplay && (
				<Button size="xs" variant="outline" onClick={() => onViewReplay(row.id)}>
					{t("Watch replay")}
				</Button>
			)}
			<WithTooltip content={t("Delete")}>
				<Button size="icon-sm" variant="ghost" onClick={onRemove} aria-label={t("Delete")}>
					<Icon icon="lucide:trash-2" className="size-3.5" />
				</Button>
			</WithTooltip>
		</div>
	);
}
