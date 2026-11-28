import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import type { Intensity } from "@/bindings/Intensity";
import type { MulliganMode } from "@/bindings/MulliganMode";
import type { Options } from "@/bindings/Options";
import type { TableState } from "@/bindings/TableState";
import { ConfirmDialog } from "@/components/confirm";
import { NumberField, Row, SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuRow } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { MissingPacksNotice } from "@/features/design/missing-packs-notice";
import { type Actions, DeckActionsContext } from "@/features/library/deck-menu";
import { DecksArea, useOrganized } from "@/features/library/decks-area";
import { type DeckSelection, DeckSelectionContext } from "@/features/library/grid-view";
import { OrganizerContext, PLAY_ORGANIZER, usePlayPrefs } from "@/features/library/preferences";
import { PropertiesDialog } from "@/features/library/properties-dialog";
import { Sidebar } from "@/features/library/sidebar";
import { useLibrary } from "@/features/library/store";
import { useTagsUi } from "@/features/library/tags-ui";
import { Toolbar } from "@/features/library/toolbar";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { openDeck } from "@/stores/deck-store";
import { useFriends as useAmigosStore } from "@/stores/friends-store";
import { useJob } from "@/stores/job-store";
import { useNet } from "@/stores/net-store";
import { useUi } from "@/stores/ui-store";
import { PLAYER_COLORS } from "./colors";
import { leave, resumeGame, start } from "./connection";
import { deckFormat, factoryOptions } from "./factory-options";
import { GeneralHistoryDialog } from "./general-history";
import { GameListDialog } from "./lists/game-list-dialog";
import { LocalGameDialog } from "./local-game";
import { MobileStartPanel, WHOLE_DECK } from "./mobile-entry";
import { MAX_NAME_LENGTH, useName } from "./name";
import { NetDialog } from "./net/net-dialog";
import { RejoinNet } from "./net/rejoin-net";
import { PlaymatDialog } from "./playmat-dialog";
import { INTENSITIES } from "./sparring/texts";
import { useMobileTable } from "./table-format";

/**
 * **La entrada a la mesa** (pestaña «Jugar»): elegir un deck de la
 * biblioteca, el formato y las opciones, y empezar en solitario; o seguir la
 * partida que quedó a medias.
 */

export function TableEntry() {
	return (
		<OrganizerContext.Provider value={PLAY_ORGANIZER}>
			<Entry />
		</OrganizerContext.Provider>
	);
}

const NO_DECKS: never[] = [];

function Entry() {
	const { t, mensaje: errorMessage } = useLang();
	// En el móvil, otra disposición con las mismas piezas (`entrada-movil.tsx`).
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	const decks = useLibrary((s) => s.decks) ?? NO_DECKS;
	const prefs = usePlayPrefs();
	const organized = useOrganized();
	const tagsUi = useTagsUi();
	const search = useRef<HTMLInputElement>(null);
	const [properties, setProperties] = useState<string | null>(null);
	const [state, setState] = useState<TableState | null>(null);
	const [chosen, setChosen] = useState<string | null>(null);
	const sparring = useUi((s) => s.mesa.sparring);
	const opponents = useUi((s) => s.mesa.rivalesFantasma);
	const [format, setFormat] = useState<Format>("commander");
	const [options, setOptions] = useState<Options>(() => factoryOptions("commander", 1));
	const name = useName((s) => s.nombre);
	const setName = useName((s) => s.poner);
	const [playmat, setPlaymat] = useState(false);
	const [discard, setDiscard] = useState(false);
	const [replace, setReplace] = useState(false);
	// Las listas para jugar del deck elegido y la que se usa.
	const [lists, setLists] = useState<DeckGameLists | null>(null);
	const [listId, setListId] = useState<string | null>(null);
	// De qué deck son las listas que hay: la sala de espera espera a tenerlas.
	const [listsFor, setListsFor] = useState<string | null>(null);
	const [editing, setEditing] = useState<{ lista: GameList | null } | null>(null);
	const [netOpen, setNetOpen] = useState(false);
	const [local, setLocal] = useState(false);
	const [history, setHistory] = useState(false);
	const [moreOptions, setMoreOptions] = useState(false);
	// Una invitación de un amigo (plan D5) o «Invitar a una partida» desde Amigos: «Jugar en red».
	const invite = useAmigosStore((s) => s.unirse);
	const inviteTo = useAmigosStore((s) => s.invitarA);
	useEffect(() => {
		if (invite || inviteTo) setNetOpen(true);
	}, [invite, inviteTo]);
	const inRoom = useNet((s) => s.papel !== null);
	const job = useJob((s) => (s.actual?.tipo === "mesa" ? s.actual : null));

	useEffect(() => {
		useLibrary
			.getState()
			.cargar()
			.catch((e) => toast.error(errorMessage(e)));
		call("table_state")
			.then(setState)
			.catch(() => setState(null));
	}, [errorMessage]);

	// Sin deck elegido, el que se abrió hace menos.
	useEffect(() => {
		if (decks.length === 0) return;
		const recent = [...decks].sort((a, b) => (b.openedAt ?? 0) - (a.openedAt ?? 0))[0];
		if (recent) setChosen((e) => (e && decks.some((d) => d.id === e) ? e : recent.id));
	}, [decks]);

	useEffect(() => {
		setLists(null);
		setListId(null);
		setListsFor(null);
		if (!chosen) return;
		call("table_lists", { deck: chosen })
			.then((l) => {
				setLists(l);
				setListId(l.listas[0]?.id ?? null);
			})
			.catch(() => setLists(null))
			.finally(() => setListsFor(chosen));
	}, [chosen]);
	/** El deck pasa del tamaño del formato: hay que elegir una lista (como `Construccion::pide_lista`). */
	const requiresList = format === "commander" && (lists?.cuentan ?? 0) > 100;
	const noList = requiresList && !listId;

	const currentFormat = useRef(format);
	currentFormat.current = format;
	// El formato de fábrica, el que se deduce del deck.
	useEffect(() => {
		if (!chosen) return;
		Promise.all([
			call("deck_details", { ids: [chosen] }),
			call("table_lists", { deck: chosen }).catch(() => null),
		])
			.then(([[d], l]) => {
				if (!d) return;
				const manual =
					useLibrary.getState().decks?.find((x) => x.id === chosen)?.kindOverride ?? null;
				const f = deckFormat(d.kind, l?.listas ?? null, manual);
				// Otro deck del mismo formato no deshace lo que se tocó (vidas, mulligan…).
				if (f === currentFormat.current) return;
				setFormat(f);
				setOptions(factoryOptions(f, 1));
			})
			.catch(() => {});
	}, [chosen]);

	/** Empezar; con una partida a medias, antes se pregunta (se perdería). */
	const askSolo = () => {
		if (!chosen) return;
		if (state?.guardada) setReplace(true);
		else void isSolo();
	};
	const isSolo = async () => {
		if (!chosen) return;
		await start({
			jugadores: [
				{
					deckId: chosen,
					nombre: name.trim() || t("Jugador"),
					color: PLAYER_COLORS[0],
					lista: listId ?? undefined,
				},
			],
			formato: format,
			variantes: {
				equipos: { tipo: "ninguno" },
				archenemy: null,
				planechase: false,
				manoPrivadaEnEquipo: false,
			},
			opciones: options,
			intensidad: sparring,
			fantasmasExtra: opponents > 1 ? opponents - 1 : undefined,
			equipos: [],
		});
	};

	const changeFormat = (f: Format) => {
		setFormat(f);
		setOptions(factoryOptions(f, 1));
	};
	const help = (k: keyof Options["ayudas"], v: boolean) =>
		setOptions({ ...options, ayudas: { ...options.ayudas, [k]: v } });

	// Ctrl+F busca, como en la biblioteca.
	useEffect(() => {
		const keyName = (e: KeyboardEvent) => {
			if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "f") return;
			if ((e.target as HTMLElement | null)?.closest('[role="dialog"],[role="alertdialog"]')) return;
			e.preventDefault();
			search.current?.focus();
			search.current?.select();
		};
		window.addEventListener("keydown", keyName);
		return () => window.removeEventListener("keydown", keyName);
	}, []);

	// Pulsar un deck lo elige; el doble clic empieza en solitario. Sin casillas
	// ni acciones que borren: aquí se viene a jugar.
	const sel: DeckSelection = {
		seleccion: [],
		casillas: false,
		abierto: chosen,
		pulsar: setChosen,
		alternar: () => {},
		marcar: () => {},
		abrir: setChosen,
		alDobleClic: (id) => {
			if (id !== chosen) setChosen(id);
			else if (!job && !noList) askSolo();
		},
	};
	const actions: Actions = {
		abrir: (id) => {
			openDeck(id)
				.then(() => useUi.getState().setVista("deck"))
				.catch((e) => toast.error(errorMessage(e)));
		},
		propiedades: setProperties,
		nuevaEtiqueta: (ids) => tagsUi.editar({ tipo: "nueva", para: ids }),
		seleccion: [],
	};

	const savedGame = state?.guardada;
	/** Lo que la red y las salas necesitan de la entrada: el deck elegido y sus opciones. */
	const prepare = {
		deckId: chosen,
		deckNombre: decks.find((d) => d.id === chosen)?.name ?? null,
		lista: listId,
		sinLista: noList,
		pideLista: requiresList,
		listas: lists,
		listo: chosen === null || listsFor === chosen,
		elegirDeck: setChosen,
		elegirLista: setListId,
		formato: format,
		opciones: options,
		nombre: name.trim() || t("Jugador"),
	};
	const formats: { valor: Format; etiqueta: string }[] = [
		{ valor: "commander", etiqueta: "Commander" },
		{ valor: "constructed", etiqueta: t("60 cartas") },
		{ valor: "limited", etiqueta: t("Limitado") },
		{ valor: "libre", etiqueta: t("Libre") },
	];
	const extraOptions = (
		<>
			<Row etiqueta={t("Vidas")}>
				<NumberField
					valor={options.vidaInicial}
					onChange={(v) => setOptions({ ...options, vidaInicial: v ?? 20 })}
					min={1}
					max={999}
					paso={1}
				/>
			</Row>
			<Row etiqueta={t("Mulligan")}>
				<SelectField<MulliganMode>
					valor={options.mulligan}
					onChange={(m) => setOptions({ ...options, mulligan: m })}
					opciones={[
						{ valor: "londres", etiqueta: t("Londres") },
						{
							valor: "londresPrimeroGratis",
							etiqueta: t("Londres, el primero gratis"),
						},
						{ valor: "amistoso", etiqueta: t("Amistoso") },
						{ valor: "libre", etiqueta: t("Libre") },
					]}
				/>
			</Row>
			<SwitchRow
				etiqueta={t("Robar al empezar el turno")}
				valor={options.ayudas.robarAlEmpezar}
				onChange={(v) => help("robarAlEmpezar", v)}
			/>
			<SwitchRow
				etiqueta={t("Enderezar al empezar el turno")}
				valor={options.ayudas.enderezarAlEmpezar}
				onChange={(v) => help("enderezarAlEmpezar", v)}
			/>
			<SwitchRow
				etiqueta={t("El primero no roba")}
				valor={options.primeroNoRoba}
				onChange={(v) => setOptions({ ...options, primeroNoRoba: v })}
			/>
			<SwitchRow
				etiqueta={t("Sumar el impuesto del comandante")}
				valor={options.ayudas.impuestoAutomatico}
				onChange={(v) => help("impuestoAutomatico", v)}
			/>
			<SwitchRow
				etiqueta={t("Contadores al entrar (lealtad, sagas)")}
				valor={options.ayudas.contadoresAlEntrar}
				onChange={(v) => help("contadoresAlEntrar", v)}
			/>
			<Row etiqueta={t("Sparring (rival fantasma)")}>
				<SelectField<Intensity>
					valor={sparring}
					onChange={(v) => useUi.getState().setMesa({ sparring: v })}
					opciones={INTENSITIES.map((i) => ({
						valor: i.valor,
						etiqueta: t(i.nombre),
					}))}
				/>
			</Row>
			<Row etiqueta={t("Rivales fantasma")}>
				<SelectField<string>
					valor={String(opponents)}
					onChange={(v) => useUi.getState().setMesa({ rivalesFantasma: Number(v) })}
					opciones={Array.from({ length: 9 }, (_, i) => ({
						valor: String(i + 1),
						etiqueta: String(i + 1),
					}))}
				/>
			</Row>
			<Button size="sm" variant="outline" disabled={!chosen} onClick={() => setPlaymat(true)}>
				<Icon icon="lucide:image" className="size-3.5" />
				{t("Tapete de este deck…")}
			</Button>
		</>
	);
	// Móvil: los cuatro en una fila, cada uno con su icono sobre el texto.
	const mobileButton = mobile
		? "h-auto min-h-14 min-w-0 flex-1 flex-col gap-0.5 px-1 py-1.5 text-[11px] leading-tight whitespace-normal [&_svg]:size-5"
		: undefined;
	const buttons = (
		<div className={cn("flex shrink-0 flex-col gap-2.5", mobile && "grid grid-cols-4 gap-1.5")}>
			{job && (
				<div className="col-span-4 flex flex-col gap-1">
					<span className="text-xs text-muted-foreground">{job.fase}</span>
					<Progress value={job.total ? (job.hechas / job.total) * 100 : 0} />
				</div>
			)}
			<WithTooltip
				content={
					!chosen
						? t("Elige un deck.")
						: noList
							? t("Este deck tiene más cartas de las que se juegan: elige una lista.")
							: null
				}
			>
				{/* El `span`: un botón desactivado no avisa al pasar por encima. */}
				<span className="flex h-full flex-col">
					<Button
						size="lg"
						disabled={!chosen || !!job || noList}
						onClick={askSolo}
						data-tutorial="mesa-solitario"
						className={mobileButton}
					>
						{job ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:play" className="size-4" />
						)}
						{t("Solitario")}
					</Button>
				</span>
			</WithTooltip>
			{/* Un deck con marcos que aquí no están (Original, Balatro): se avisa y se bajan. */}
			<MissingPacksNotice deckId={chosen} className="col-span-4" />
			{/* Con el dedo no hay tooltip: el porqué de «Solitario» desactivado se lee aquí. */}
			{(!chosen || noList) && (
				<p className="col-span-4 hidden text-[11px] text-muted-foreground [[data-tactil]_&]:block">
					{!chosen
						? t("Elige un deck.")
						: t("Este deck tiene más cartas de las que se juegan: elige una lista.")}
				</p>
			)}
			<Button
				size="lg"
				variant="outline"
				onClick={() => useAmigosStore.getState().abrir()}
				data-tutorial="mesa-amigos"
				className={mobileButton}
			>
				<Icon icon="lucide:users" className="size-4" />
				{t("Con amigos…")}
			</Button>
			<Button
				size="lg"
				variant="outline"
				disabled={!!job}
				onClick={() => setLocal(true)}
				className={mobileButton}
			>
				<Icon icon="lucide:user" className="size-4" />
				{t("Partida local…")}
			</Button>
			<Button
				size="lg"
				variant={inRoom ? "default" : "outline"}
				onClick={() => setNetOpen(true)}
				data-tutorial="mesa-red"
				className={mobileButton}
			>
				<Icon icon="lucide:plug" className="size-4" />
				{inRoom ? t("Volver a la partida en red") : t("En red…")}
			</Button>
		</div>
	);
	const dialogs = (
		<>
			{chosen && editing && (
				<GameListDialog
					abierto
					onCerrar={() => setEditing(null)}
					deckId={chosen}
					formato={format}
					lista={editing.lista}
					onGuardada={(l) => {
						setLists((x) =>
							x
								? {
										...x,
										listas: [...x.listas.filter((y) => y.id !== l.id), l].sort((a, b) =>
											a.nombre.localeCompare(b.nombre),
										),
									}
								: x,
						);
						setListId(l.id);
					}}
					onBorrada={(id) => {
						setLists((x) => (x ? { ...x, listas: x.listas.filter((y) => y.id !== id) } : x));
						setListId((current) => (current === id ? null : current));
					}}
				/>
			)}
			<LocalGameDialog
				abierto={local}
				onCerrar={() => setLocal(false)}
				decks={decks}
				deckInicial={chosen}
				hayGuardada={!!savedGame}
			/>
			<GeneralHistoryDialog abierto={history} onCerrar={() => setHistory(false)} />
			<PropertiesDialog
				id={properties}
				onCerrar={() => setProperties(null)}
				onNuevaEtiqueta={(recipient) => tagsUi.editar({ tipo: "nueva", para: recipient })}
			/>
			{tagsUi.dialogos}
			<NetDialog abierto={netOpen} onCerrar={() => setNetOpen(false)} preparar={prepare} />
			<PlaymatDialog abierto={playmat} onCerrar={() => setPlaymat(false)} deckId={chosen} />
			<ConfirmDialog
				abierto={replace}
				onCerrar={() => setReplace(false)}
				titulo={t("¿Empezar otra partida?")}
				descripcion={t("La partida a medias se pierde.")}
				accion={t("Empezar otra")}
				destructiva
				onConfirmar={() => void isSolo()}
			/>
			<ConfirmDialog
				abierto={discard}
				onCerrar={() => setDiscard(false)}
				titulo={t("¿Descartar la partida?")}
				descripcion={t("La partida a medias se pierde.")}
				accion={t("Descartar")}
				destructiva
				onConfirmar={() => {
					void leave().then(() => setState({ abierta: false, deckIds: [], guardada: null }));
				}}
			/>
		</>
	);
	if (mobile) {
		// Móvil: los decks se quedan con la pantalla y el panel de empezar
		// (`entrada-movil.tsx`) va fijo abajo de pie y a la derecha de lado.
		return (
			<DeckActionsContext.Provider value={actions}>
				<DeckSelectionContext.Provider value={sel}>
					<div
						className={cn("flex h-full min-h-0 min-w-0", horizontal ? "flex-row" : "flex-col")}
						data-tutorial="mesa-entrada"
					>
						<section className="flex min-h-0 min-w-0 flex-1 flex-col">
							<Toolbar
								ref={search}
								titulo={t("Elige un deck")}
								enUnaFila
								acciones={null}
								menu={
									<MenuRow
										icono="lucide:history"
										texto={t("Historial")}
										onClick={() => setHistory(true)}
									/>
								}
							/>
							<div className="flex min-h-0 min-w-0 flex-1">
								{/* La barra lateral del móvil es una hoja (la abre «Etiquetas»). */}
								<Sidebar
									onNuevaEtiqueta={() => tagsUi.editar({ tipo: "nueva", para: [] })}
									onEditarEtiqueta={(tag) => tagsUi.editar({ tipo: "editar", tag })}
									onBorrarEtiqueta={tagsUi.borrar}
								/>
								<DecksArea org={organized} />
							</div>
						</section>
						<MobileStartPanel
							lado={horizontal}
							extra={<RejoinNet />}
							guardada={
								savedGame
									? {
											texto: t("{deck} · turno {turno}", {
												deck: savedGame.mazos.join(", "),
												turno: savedGame.turno,
											}),
											seguir: () => void resumeGame(),
											descartar: () => setDiscard(true),
											ocupado: !!job,
										}
									: null
							}
							nombre={name}
							onNombre={setName}
							formato={format}
							formatos={formats}
							onFormato={changeFormat}
							listas={chosen ? lists : null}
							listaId={listId}
							onLista={setListId}
							pideLista={requiresList}
							sinLista={noList}
							onNuevaLista={() => setEditing({ lista: null })}
							onEditarLista={() =>
								setEditing({
									lista: lists?.listas.find((l) => l.id === listId) ?? null,
								})
							}
							opciones={extraOptions}
							abiertas={moreOptions}
							onAbiertas={setMoreOptions}
							botones={buttons}
						/>
						{dialogs}
					</div>
				</DeckSelectionContext.Provider>
			</DeckActionsContext.Provider>
		);
	}
	return (
		<DeckActionsContext.Provider value={actions}>
			<DeckSelectionContext.Provider value={sel}>
				<div className={"flex h-full min-h-0 gap-2.5 p-2.5"} data-tutorial="mesa-entrada">
					<section
						className={cn(
							"flex min-h-0 flex-1 flex-col overflow-hidden rounded-lg border bg-card/40",
						)}
					>
						<Toolbar
							ref={search}
							titulo={t("Elige un deck")}
							acciones={
								<Button size="sm" variant="outline" onClick={() => setHistory(true)}>
									<Icon icon="lucide:history" />
									{t("Historial")}
								</Button>
							}
						/>
						<div className="flex min-h-0 flex-1">
							{prefs.lateral && (
								<Sidebar
									onNuevaEtiqueta={() => tagsUi.editar({ tipo: "nueva", para: [] })}
									onEditarEtiqueta={(tag) => tagsUi.editar({ tipo: "editar", tag })}
									onBorrarEtiqueta={tagsUi.borrar}
								/>
							)}
							<DecksArea org={organized} />
						</div>
					</section>

					<aside className={cn("flex min-h-0 shrink-0 flex-col gap-2.5", "w-80")}>
						<RejoinNet />
						{savedGame && (
							<section className="flex flex-col gap-2.5 rounded-lg border border-primary/40 bg-primary/5 p-2.5">
								<h3 className="text-xs font-semibold">{t("Partida a medias")}</h3>
								<p className="text-xs text-muted-foreground">
									{t("{deck} · turno {turno}", {
										deck: savedGame.mazos.join(", "),
										turno: savedGame.turno,
									})}
								</p>
								<div className="flex gap-2.5">
									<Button
										size="sm"
										className="flex-1"
										disabled={!!job}
										onClick={() => void resumeGame()}
									>
										<Icon icon="lucide:play" className="size-3.5" />
										{t("Seguir la partida")}
									</Button>
									<Button size="sm" variant="outline" onClick={() => setDiscard(true)}>
										<Icon icon="lucide:trash-2" className="size-3.5" />
										{t("Descartar")}
									</Button>
								</div>
							</section>
						)}
						{/* Las opciones se desplazan; los botones de empezar, siempre a la vista. */}
						<ScrollArea className="min-h-0 flex-1">
							<div className="p-1">
								<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
									<Row etiqueta={t("Tu nombre")}>
										<div className="relative">
											<Icon
												icon="lucide:user"
												className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
											/>
											<Input
												value={name}
												onChange={(e) => setName(e.target.value)}
												placeholder={t("Jugador")}
												maxLength={MAX_NAME_LENGTH}
												className="h-7 w-36 pl-7 text-xs"
											/>
										</div>
									</Row>
									<Row etiqueta={t("Formato")}>
										<SelectField<Format>
											valor={format}
											onChange={changeFormat}
											opciones={formats}
										/>
									</Row>
									{chosen && lists && (
										<div className="flex flex-col gap-1.5" data-tutorial="mesa-lista">
											<Row etiqueta={t("Lista para jugar")}>
												{requiresList && lists.listas.length === 0 ? (
													<span className="text-xs text-muted-foreground">
														{t("Ninguna todavía")}
													</span>
												) : (
													<SelectField<string>
														valor={listId ?? WHOLE_DECK}
														onChange={(v) => setListId(v === WHOLE_DECK ? null : v)}
														opciones={[
															...(requiresList
																? []
																: [
																		{
																			valor: WHOLE_DECK,
																			etiqueta: t("Todo el deck ({n})", { n: lists.cuentan }),
																		},
																	]),
															...lists.listas.map((l) => ({ valor: l.id, etiqueta: l.nombre })),
														]}
													/>
												)}
											</Row>
											<div className="flex justify-end gap-1.5">
												<Button
													size="sm"
													variant="outline"
													onClick={() => setEditing({ lista: null })}
												>
													<Icon icon="lucide:plus" className="size-3.5" />
													{t("Nueva lista…")}
												</Button>
												<Button
													size="sm"
													variant="outline"
													disabled={!listId}
													onClick={() =>
														setEditing({
															lista: lists.listas.find((l) => l.id === listId) ?? null,
														})
													}
												>
													<Icon icon="lucide:pencil" className="size-3.5" />
													{t("Editar…")}
												</Button>
											</div>
											{noList && (
												<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
													<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
													{t(
														"Este deck tiene {n} cartas y en Commander se juega con 100: haz una lista con el comandante y 99 más.",
														{ n: lists.cuentan },
													)}
												</p>
											)}
										</div>
									)}
									{extraOptions}
								</section>
							</div>
						</ScrollArea>
						{buttons}
					</aside>
					{dialogs}
				</div>
			</DeckSelectionContext.Provider>
		</DeckActionsContext.Provider>
	);
}
