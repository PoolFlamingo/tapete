import { DndContext, type DragEndEvent, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ConfirmDialog } from "@/components/confirm";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { PLAYER_COLORS } from "./colors";
import { start } from "./connection";
import {
	GameSettings,
	SortableRow,
	StartingPlayerRow,
	TeamSelector,
	TeamsWarning,
} from "./game-settings";
import { GameListDialog } from "./lists/game-list-dialog";
import {
	applyOrder,
	buildConfig,
	DEFAULT_LOCAL_SETTINGS,
	type LocalSeat,
	type LocalSettings,
	MAX_PLAYERS,
	orderAfterMove,
	randomOrder,
	settingsAfterRemove,
	settingsAfterReorder,
	teamsProblem,
} from "./local-config";
import { seatButtons } from "./seat-buttons";

/** El valor del selector de listas para jugar con el deck entero (Radix no admite «»). */
const WHOLE_DECK = "*";

/** El deck pasa del tamaño del formato: hay que elegir una lista (como `Construccion::pide_lista`). */
const requiresList = (l: DeckGameLists | undefined, format: Format) =>
	format === "commander" && (l?.cuentan ?? 0) > 100;

/**
 * **Partida local** (Fase G): de 2 a 10 jugadores en este mismo equipo, cada
 * uno con un deck de la biblioteca. Quien mira es quien juega: los chips de
 * jugador de la mesa pasan de un tablero a otro, con su mano a la vista.
 */
export function LocalGameDialog({
	abierto: isOpen,
	onCerrar: onClose,
	decks,
	deckInicial: initialDeck,
	hayGuardada: hasSavedGame = false,
}: {
	abierto: boolean;
	onCerrar: () => void;
	decks: DeckSummary[];
	deckInicial: string | null;
	/** Hay una partida a medias: empezar otra la pierde, así que se pregunta. */
	hayGuardada?: boolean;
}) {
	const { t, mensaje: errorMessage } = useLang();
	const [settings, setSettings] = useState<LocalSettings>(DEFAULT_LOCAL_SETTINGS);
	const [seats, setSeats] = useState<LocalSeat[]>([]);
	const [starting, setStarting] = useState(false);
	// Las listas para jugar de cada deck que se sienta a la mesa, y la que se edita.
	const [lists, setLists] = useState<Record<string, DeckGameLists>>({});
	const [editing, setEditing] = useState<{ asiento: number; lista: GameList | null } | null>(null);

	// Al abrir: dos asientos con el deck que hubiera elegido en la entrada.
	useEffect(() => {
		if (!isOpen) return;
		const d = initialDeck ?? decks[0]?.id ?? "";
		setSeats([
			{ nombre: `${t("Jugador")} 1`, deckId: d, equipo: null },
			{ nombre: `${t("Jugador")} 2`, deckId: d, equipo: null },
		]);
	}, [isOpen, initialDeck, decks, t]);

	// Se leen las listas de cada deck elegido (una vez por deck).
	useEffect(() => {
		if (!isOpen) return;
		for (const id of new Set(seats.map((a) => a.deckId))) {
			if (!id || lists[id]) continue;
			call("table_lists", { deck: id })
				.then((l) => setLists((x) => ({ ...x, [id]: l })))
				.catch(() => {});
		}
	}, [isOpen, seats, lists]);

	// Un deck que pasa del tamaño del formato empieza con su primera lista (se puede cambiar).
	useEffect(() => {
		setSeats((a) => {
			let handleChange = false;
			const n = a.map((x) => {
				const l = lists[x.deckId];
				if (x.lista === undefined && requiresList(l, settings.formato) && l?.listas[0]) {
					handleChange = true;
					return { ...x, lista: l.listas[0].id };
				}
				return x;
			});
			return handleChange ? n : a;
		});
	}, [lists, settings.formato]);

	const change = (i: number, c: Partial<LocalSeat>) =>
		setSeats((a) => a.map((x, k) => (k === i ? { ...x, ...c } : x)));
	const changeSettings = (c: Partial<LocalSettings>) => setSettings((a) => ({ ...a, ...c }));
	/** Cambia el orden de los asientos; quien empieza y el archienemigo se quedan con su jugador. */
	const reorder = (order: number[]) => {
		setSeats((a) => applyOrder(a, order));
		setSettings((a) => settingsAfterReorder(a, order));
	};
	const remove = (i: number) => {
		setSeats((a) => a.filter((_, k) => k !== i));
		setSettings((a) => settingsAfterRemove(a, i));
	};
	const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
	const onRelease = (e: DragEndEvent) => {
		if (e.over && e.over.id !== e.active.id) {
			reorder(orderAfterMove(seats.length, Number(e.active.id), Number(e.over.id)));
		}
	};
	const problem = teamsProblem(seats, settings.modo);
	const noList = (a: LocalSeat) => requiresList(lists[a.deckId], settings.formato) && !a.lista;
	const complete =
		seats.length >= 2 && seats.every((a) => a.deckId && a.nombre.trim() && !noList(a)) && !problem;
	const format = settings.formato;
	const teamName = (n: number) => t("Equipo {n}", { n });
	const seatName = (i: number) => seats[i]?.nombre.trim() || `${t("Jugador")} ${i + 1}`;
	const byTeams = settings.modo === "equipos";

	const [replace, setReplace] = useState(false);
	// Por qué no se puede empezar (el botón lo dice al pasar por encima).
	const whyNot =
		seats.length < 2
			? t("Hacen falta al menos 2 jugadores.")
			: seats.some((a) => !a.deckId || !a.nombre.trim())
				? t("A algún jugador le falta el deck o el nombre.")
				: seats.some(noList)
					? t("A algún jugador le falta elegir la lista.")
					: problem
						? t("Revisa los equipos.")
						: null;
	const beginGame = async () => {
		setStarting(true);
		try {
			const config = buildConfig(seats, settings, teamName, t("Contra el archienemigo"));
			if (await start(config)) onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setStarting(false);
		}
	};

	return (
		<Dialog open={isOpen} onOpenChange={(v) => !v && onClose()}>
			<AdaptiveDialog className="flex max-w-3xl flex-col">
				<DialogHeader>
					<DialogTitle>{t("Partida local")}</DialogTitle>
					<DialogDescription>
						{t(
							"Varios jugadores en este equipo, cada uno con su deck. Pasas de un tablero a otro con los chips de jugador.",
						)}
					</DialogDescription>
				</DialogHeader>
				{/* Todo lo de en medio se desplaza: los botones, siempre a la vista. */}
				<DialogCuerpo>
					<div className="flex flex-col gap-2.5">
						<Row etiqueta={t("Formato")}>
							<SelectField<Format>
								valor={format}
								onChange={(f) => changeSettings({ formato: f })}
								opciones={[
									{ valor: "commander", etiqueta: "Commander" },
									{ valor: "constructed", etiqueta: t("60 cartas") },
									{ valor: "limited", etiqueta: t("Limitado") },
									{ valor: "libre", etiqueta: t("Libre") },
								]}
							/>
						</Row>
						<GameSettings
							ajustes={settings}
							onChange={changeSettings}
							formato={format}
							asientos={seats.length}
							nombreDeAsiento={seatName}
						/>
						<div>
							<DndContext sensors={sensors} onDragEnd={onRelease}>
								<div className="flex flex-col gap-1.5 p-1">
									{seats.map((a, i) => (
										<SortableRow
											key={i}
											i={i}
											etiqueta={t("Mover a {jugador}", {
												jugador: a.nombre.trim() || `${t("Jugador")} ${i + 1}`,
											})}
											alMover={seatButtons(seats.length, i, reorder)}
										>
											<span
												className="size-3 shrink-0 rounded-full"
												style={{ background: PLAYER_COLORS[i % PLAYER_COLORS.length] }}
											/>
											<Input
												value={a.nombre}
												onChange={(e) => change(i, { nombre: e.target.value })}
												className="h-7 w-36 text-xs"
												aria-label={t("Nombre")}
											/>
											<SelectField<string>
												valor={a.deckId}
												onChange={(v) => change(i, { deckId: v, lista: undefined })}
												ancho="min-w-[8rem] flex-1"
												opciones={decks.map((d) => ({ valor: d.id, etiqueta: d.name }))}
											/>
											{(lists[a.deckId]?.listas.length ?? 0) > 0 ||
											requiresList(lists[a.deckId], format) ? (
												<SeatGameList
													lista={lists[a.deckId]}
													valor={a.lista}
													obligatoria={requiresList(lists[a.deckId], format)}
													onChange={(list) => change(i, { lista: list })}
													onEditar={() =>
														setEditing({
															asiento: i,
															lista: lists[a.deckId]?.listas.find((l) => l.id === a.lista) ?? null,
														})
													}
												/>
											) : null}
											{byTeams && (
												<TeamSelector
													equipo={a.equipo}
													onChange={(team) => change(i, { equipo: team })}
												/>
											)}
											<Button
												size="icon"
												variant="ghost"
												className="size-7"
												disabled={seats.length <= 2}
												onClick={() => remove(i)}
												aria-label={t("Quitar")}
											>
												<Icon icon="lucide:x" className="size-3.5" />
											</Button>
										</SortableRow>
									))}
								</div>
							</DndContext>
						</div>
						<StartingPlayerRow
							ajustes={settings}
							onChange={changeSettings}
							asientos={seats.length}
							nombreDeAsiento={seatName}
						/>
						<p className="text-xs text-muted-foreground">
							{t(
								"Se juega por asientos, de arriba abajo: arrastra a los jugadores para cambiar el orden.",
							)}
						</p>
						<div className="flex gap-2">
							<Button
								size="sm"
								variant="outline"
								disabled={seats.length >= MAX_PLAYERS}
								onClick={() =>
									setSeats((x) => [
										...x,
										{
											nombre: `${t("Jugador")} ${x.length + 1}`,
											deckId: x[x.length - 1]?.deckId ?? decks[0]?.id ?? "",
											equipo: null,
										},
									])
								}
							>
								<Icon icon="lucide:plus" className="size-3.5" />
								{t("Añadir jugador")}
							</Button>
							<Button
								size="sm"
								variant="outline"
								onClick={() => reorder(randomOrder(seats.length))}
							>
								<Icon icon="lucide:shuffle" className="size-3.5" />
								{t("Mezclar los asientos")}
							</Button>
						</div>
						{seats.some(noList) && (
							<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
								<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
								{t(
									"{jugadores}: su deck tiene más de 100 cartas y en Commander se juega con 100. Haz una lista con el comandante y 99 más.",
									{
										jugadores: seats
											.map((a, i) => (noList(a) ? seatName(i) : null))
											.filter(Boolean)
											.join(", "),
									},
								)}
							</p>
						)}
						{editing && seats[editing.asiento] && (
							<GameListDialog
								abierto
								onCerrar={() => setEditing(null)}
								deckId={seats[editing.asiento]?.deckId ?? ""}
								formato={format}
								lista={editing.lista}
								onGuardada={(l) => {
									const deck = seats[editing.asiento]?.deckId ?? "";
									setLists((x) => {
										const current = x[deck];
										return current
											? {
													...x,
													[deck]: {
														...current,
														listas: [...current.listas.filter((y) => y.id !== l.id), l].sort(
															(a, b) => a.nombre.localeCompare(b.nombre),
														),
													},
												}
											: x;
									});
									change(editing.asiento, { lista: l.id });
								}}
								onBorrada={(id) => {
									const deck = seats[editing.asiento]?.deckId ?? "";
									setLists((x) => {
										const current = x[deck];
										return current
											? {
													...x,
													[deck]: { ...current, listas: current.listas.filter((y) => y.id !== id) },
												}
											: x;
									});
									setSeats((a) => a.map((y) => (y.lista === id ? { ...y, lista: undefined } : y)));
								}}
							/>
						)}
						<TeamsWarning asientos={seats} modo={settings.modo} />
					</div>
				</DialogCuerpo>
				<DialogFooter>
					{/* Con el dedo no hay tooltip: el porqué de «Empezar» desactivado se lee aquí. */}
					{!complete && whyNot && (
						<p className="hidden text-xs text-muted-foreground [[data-tactil]_&]:block">{whyNot}</p>
					)}
					<Button variant="outline" onClick={onClose}>
						{t("Cancelar")}
					</Button>
					<WithTooltip content={complete ? null : whyNot}>
						{/* El `span`: un botón desactivado no avisa al pasar por encima. */}
						<span className="[[data-formato=movil]_&]:flex [[data-formato=movil]_&>button]:flex-1">
							<Button
								className="[[data-formato=movil]_&]:flex-1"
								disabled={!complete || starting}
								onClick={() => (hasSavedGame ? setReplace(true) : void beginGame())}
							>
								{starting ? (
									<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
								) : (
									<Icon icon="lucide:play" className="size-4" />
								)}
								{t("Empezar")}
							</Button>
						</span>
					</WithTooltip>
				</DialogFooter>
			</AdaptiveDialog>
			<ConfirmDialog
				abierto={replace}
				onCerrar={() => setReplace(false)}
				titulo={t("¿Empezar otra partida?")}
				descripcion={t("La partida a medias se pierde.")}
				accion={t("Empezar otra")}
				destructiva
				onConfirmar={() => void beginGame()}
			/>
		</Dialog>
	);
}

/**
 * La lista para jugar de un asiento: la de la lista de este deck o el deck
 * entero (si no pasa del tamaño del formato), y un botón para crear o editar
 * la elegida. Cada jugador tiene la suya.
 */
function SeatGameList({
	lista: list,
	valor: value,
	obligatoria: required,
	onChange,
	onEditar: onEdit,
}: {
	lista: DeckGameLists | undefined;
	valor: string | undefined;
	obligatoria: boolean;
	onChange: (id: string | undefined) => void;
	onEditar: () => void;
}) {
	const { t } = useLang();
	return (
		<>
			<SelectField<string>
				valor={value ?? WHOLE_DECK}
				onChange={(v) => onChange(v === WHOLE_DECK ? undefined : v)}
				ancho="w-36"
				ariaLabel={t("Lista para jugar")}
				opciones={[
					...(required
						? []
						: [
								{
									valor: WHOLE_DECK,
									etiqueta: t("Todo el deck ({n})", { n: list?.cuentan ?? 0 }),
								},
							]),
					...(list?.listas ?? []).map((l) => ({ valor: l.id, etiqueta: l.nombre })),
				]}
			/>
			<WithTooltip content={value ? t("Editar la lista…") : t("Nueva lista…")}>
				<Button
					size="icon"
					variant="outline"
					className="size-7"
					onClick={onEdit}
					aria-label={value ? t("Editar la lista…") : t("Nueva lista…")}
				>
					{value ? (
						<Icon icon="lucide:pencil" className="size-3.5" />
					) : (
						<Icon icon="lucide:plus" className="size-3.5" />
					)}
				</Button>
			</WithTooltip>
		</>
	);
}
