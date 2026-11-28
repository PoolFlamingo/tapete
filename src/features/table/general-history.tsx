import { useCallback, useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { Format } from "@/bindings/Format";
import type { GameRow } from "@/bindings/GameRow";
import type { HistoryPlayer } from "@/bindings/HistoryPlayer";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ConfirmDialog } from "@/components/confirm";
import { SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { LoadState } from "@/components/load-state";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { winRate } from "@/features/library/deck-games";
import { useDateFormat } from "@/features/library/parts";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { WIN_METHODS } from "./dialogs/finish";
import { formatDuration } from "./game-end-logic";
import {
	EMPTY_FILTER,
	filterGames,
	type HistoryFilter,
	hasFilter,
	MAX_ROW_SEATS,
	type OutcomeFilter,
} from "./history-logic";
import { viewHistoryReplay } from "./replay";

/** Cuántas partidas se piden cada vez. */
const PAGE_SIZE = 100;

/**
 * **El historial general** (J1): todas las partidas terminadas, de todos los
 * decks, con el deck y la lista para jugar que llevó cada asiento (las N
 * cartas elegidas cuando el deck tiene más de las que caben). Se filtra por
 * texto, resultado y formato; desde aquí se ve la repetición o se borra la
 * partida. Rust pagina; los filtros se aplican a lo ya cargado.
 */
export function GeneralHistoryDialog({
	abierto: isOpen,
	onCerrar: onClose,
}: {
	abierto: boolean;
	onCerrar: () => void;
}) {
	const { t, mensaje: errorMessage } = useLang();
	const formatDate = useDateFormat();
	const [rows, setRows] = useState<GameRow[] | null>(null);
	const [total, setTotal] = useState(0);
	const [wins, setWins] = useState(0);
	const [loading, setLoading] = useState(false);
	const [error, setError] = useState<unknown>(null);
	const [filter, setFilter] = useState<HistoryFilter>(EMPTY_FILTER);
	const [toDelete, setToDelete] = useState<string | null>(null);

	const load = useCallback(
		async (start: number) => {
			setLoading(true);
			setError(null);
			try {
				const h = await call("all_games", { limit: PAGE_SIZE, from: start });
				setRows((old) => (start === 0 ? h.filas : [...(old ?? []), ...h.filas]));
				setTotal(h.total);
				setWins(h.victorias);
			} catch (e) {
				// La primera página, en su sitio (con «Reintentar»); las demás, aviso.
				if (start === 0) setError(e);
				else toast.error(errorMessage(e));
			} finally {
				setLoading(false);
			}
		},
		[errorMessage],
	);
	useEffect(() => {
		if (!isOpen) return;
		setRows(null);
		setFilter(EMPTY_FILTER);
		void load(0);
	}, [isOpen, load]);

	const visibleItems = useMemo(() => filterGames(rows ?? [], filter), [rows, filter]);
	const remaining = rows !== null && rows.length < total;

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="max-w-3xl" data-tutorial="mesa-historial">
				<DialogHeader>
					<DialogTitle>{t("Game history")}</DialogTitle>
					<DialogDescription>
						{t("All your finished games, with the deck and the play list of each seat.")}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-wrap items-center gap-2">
					<div className="relative min-w-48 flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={filter.texto}
							onChange={(e) => setFilter({ ...filter, texto: e.target.value })}
							placeholder={t("Search by deck, list, player or note…")}
							aria-label={t("Search by deck, list, player or note…")}
							className="h-7 pl-7 text-xs"
						/>
					</div>
					<SelectField<OutcomeFilter>
						valor={filter.resultado}
						onChange={(result) => setFilter({ ...filter, resultado: result })}
						ancho="w-48"
						ariaLabel={t("Result")}
						opciones={[
							{ valor: "todas", etiqueta: t("All results") },
							{ valor: "ganadas", etiqueta: t("Wins") },
							{ valor: "perdidas", etiqueta: t("Losses") },
						]}
					/>
					<SelectField<Format | "todos">
						valor={filter.formato}
						onChange={(format) => setFilter({ ...filter, formato: format })}
						ancho="w-44"
						ariaLabel={t("Format")}
						opciones={[
							{ valor: "todos", etiqueta: t("All formats") },
							{ valor: "commander", etiqueta: "Commander" },
							{ valor: "constructed", etiqueta: t("60 cards") },
							{ valor: "limited", etiqueta: t("Limited") },
							{ valor: "libre", etiqueta: t("Free") },
						]}
					/>
				</div>
				{rows === null ? (
					<LoadState error={error} onReintentar={() => void load(0)} className="h-56" />
				) : total === 0 ? (
					<p className="rounded-lg border p-6 text-center text-xs text-muted-foreground">
						{t("You haven't finished any game yet.")}
					</p>
				) : (
					<>
						<p className="text-xs tabular-nums">
							{t("Games: {partidas} · Wins: {victorias} ({porcentaje}%)", {
								partidas: total,
								victorias: wins,
								porcentaje: winRate(total, wins),
							})}
							{hasFilter(filter) && ` · ${t("With the filter: {n}", { n: visibleItems.length })}`}
							{hasFilter(filter) && remaining && ` · ${t("more not loaded yet")}`}
						</p>
						<ScrollArea className="rounded-lg border" viewportClassName="max-h-[26rem]">
							<div className="flex flex-col divide-y">
								{visibleItems.map((f) => (
									<HistoryRow
										key={f.id}
										fila={f}
										fecha={formatDate(f.terminada)}
										onBorrar={() => setToDelete(f.id)}
										onVerRepeticion={(id) =>
											void viewHistoryReplay(id).then((ok) => ok && onClose())
										}
									/>
								))}
								{visibleItems.length === 0 && (
									<div className="flex flex-col items-center gap-2.5 p-6 text-xs text-muted-foreground">
										<p className="text-center">
											{remaining
												? t("None of the loaded games match the filter.")
												: t("No game matches the filter.")}
										</p>
										<Button size="sm" variant="outline" onClick={() => setFilter(EMPTY_FILTER)}>
											<Icon icon="lucide:filter-x" className="size-4" />
											{t("Clear filters")}
										</Button>
									</div>
								)}
							</div>
						</ScrollArea>
						{remaining && (
							<Button
								size="sm"
								variant="outline"
								className="self-center"
								disabled={loading}
								onClick={() => void load(rows.length)}
							>
								{t("Load more ({n})", { n: total - rows.length })}
							</Button>
						)}
					</>
				)}
				<ConfirmDialog
					abierto={toDelete !== null}
					onCerrar={() => setToDelete(null)}
					titulo={t("Delete this game from the history?")}
					descripcion={t("Its replay is deleted too.")}
					accion={t("Delete")}
					destructiva
					onConfirmar={async () => {
						if (toDelete === null) return;
						try {
							await call("game_delete", { id: toDelete });
							await load(0);
						} catch (e) {
							toast.error(errorMessage(e));
						}
					}}
				/>
			</AdaptiveDialog>
		</Dialog>
	);
}

function HistoryRow({
	fila: row,
	fecha: formatDate,
	onBorrar: onDelete,
	onVerRepeticion: onViewReplay,
}: {
	fila: GameRow;
	fecha: string;
	onBorrar: () => void;
	onVerRepeticion: (id: string) => void;
}) {
	const { t } = useLang();
	const how = WIN_METHODS.find((c) => c.valor === row.como)?.nombre;
	const seats = row.jugadores.slice(0, MAX_ROW_SEATS);
	const rest = row.jugadores.length - seats.length;
	return (
		<div className="flex items-start gap-2 p-2 text-xs">
			<span
				className={cn(
					"flex w-20 shrink-0 items-center gap-1 pt-0.5 font-medium",
					row.gano ? "text-primary" : "text-muted-foreground",
				)}
			>
				{row.gano && <Icon icon="game-icons:trophy-cup" className="size-3.5" />}
				{row.gano ? t("Win") : row.puesto === 0 ? "—" : t("Place {puesto}", { puesto: row.puesto })}
			</span>
			<span className="flex min-w-0 flex-1 flex-col gap-0.5">
				{seats.map((j) => (
					<HistorySeat key={j.jugador} j={j} solo={row.jugadores.length === 1} />
				))}
				{rest > 0 && (
					<span className="text-[11px] text-muted-foreground">
						{t("and {n} more", { n: rest })}
					</span>
				)}
				<span className="truncate text-[11px] text-muted-foreground">
					{[
						formatDate,
						how ? t(how) : null,
						t("Rounds: {rondas} · Duration: {duracion}", {
							rondas: row.rondas,
							duracion: formatDuration(row.duracionMs),
						}),
					]
						.filter(Boolean)
						.join(" · ")}
				</span>
			</span>
			{row.repetible && (
				<Button size="xs" variant="outline" onClick={() => onViewReplay(row.id)}>
					{t("Watch replay")}
				</Button>
			)}
			<WithTooltip content={t("Delete")}>
				<Button size="icon-sm" variant="ghost" onClick={onDelete} aria-label={t("Delete")}>
					<Icon icon="lucide:trash-2" className="size-3.5" />
				</Button>
			</WithTooltip>
		</div>
	);
}

/** Un asiento: quién, con qué deck y con qué lista (si no fue el deck entero). */
function HistorySeat({ j, solo }: { j: HistoryPlayer; solo: boolean }) {
	const { t } = useLang();
	return (
		<span className="flex min-w-0 items-center gap-1.5">
			<span className="size-2 shrink-0 rounded-full" style={{ background: j.color }} />
			{!solo && <span className="shrink-0 font-medium">{j.nombre}</span>}
			<span className="truncate">{j.deck || t("Another player's deck")}</span>
			{j.lista !== "" && (
				<span className="shrink-0 rounded bg-muted px-1 text-[10px] text-muted-foreground">
					{t("List: {lista} · {n} cards", { lista: j.lista, n: j.cartasLista })}
				</span>
			)}
			{j.lista === "" && j.listaId !== "" && (
				<span className="shrink-0 rounded bg-muted px-1 text-[10px] text-muted-foreground">
					{t("List deleted")}
				</span>
			)}
			{!solo && j.puesto > 0 && (
				<span className="ml-auto shrink-0 text-[10px] text-muted-foreground tabular-nums">
					{t("Place {puesto}", { puesto: j.puesto })}
				</span>
			)}
		</span>
	);
}
