import { DndContext, type DragEndEvent, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import { useCallback, useEffect, useRef, useState } from "react";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import type { Options } from "@/bindings/Options";
import type { RolEnSala } from "@/bindings/RolEnSala";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { call } from "@/lib/ipc";
import { friendName, useFriends } from "@/stores/friends-store";
import { useJob } from "@/stores/job-store";
import { useNet } from "@/stores/net-store";
import { PLAYER_COLORS } from "../colors";
import {
	GameSettings,
	SortableRow,
	StartingPlayerRow,
	TeamSelector,
	TeamsWarning,
} from "../game-settings";
import {
	applyOrder,
	buildConfig,
	DEFAULT_LOCAL_SETTINGS,
	type LocalSeat,
	type LocalSettings,
	orderAfterMove,
	randomOrder,
	settingsAfterRemove,
	settingsAfterReorder,
	teamsProblem,
} from "../local-config";
import { HOST_ID, sameOrder, seatedIds, syncSeats } from "../room-config";
import { seatButtons } from "../seat-buttons";
import { copyText, shareText, useCanShare } from "../share";
import { cleanDirectCode } from "./code";
import { InviteFriends } from "./invite-friends";
import {
	changeGuestDeck,
	changeHostDeck,
	changeNickname,
	createGame,
	joinGame,
	leaveNet,
	refreshNet,
	startNetGame,
} from "./net-connection";
import { type AppliedChoice, RoomChoice } from "./room-choice";

/** Lo que trae la entrada de la mesa: el deck elegido y sus opciones. */
export type Preparation = {
	deckId: string | null;
	deckNombre: string | null;
	lista: string | null;
	/** El deck pide una lista y no hay ninguna elegida. */
	sinLista: boolean;
	/** El deck pasa del tamaño del formato: no vale jugar con todo el deck. */
	pideLista: boolean;
	/** Las listas para jugar del deck elegido (`null` mientras se leen). */
	listas: DeckGameLists | null;
	/** Ya se leyeron las listas del deck elegido (o no hay deck). */
	listo: boolean;
	/** Cambia el deck y la lista desde la sala de espera (son los de la entrada de «Jugar»). */
	elegirDeck: (id: string) => void;
	elegirLista: (id: string | null) => void;
	formato: Format;
	opciones: Options;
	nombre: string;
};

/**
 * **Jugar en red con un código** (sin servidor): crear una partida y pasar
 * el código, o pegar el de otro para jugar o mirar. Con la partida creada,
 * la sala de espera: quién hay, con qué deck, y «Empezar» para el
 * anfitrión. Las salas con servidor llegan con la Fase F.
 */
export function NetDialog({
	abierto: isOpen,
	onCerrar: onClose,
	preparar: prepare,
}: {
	abierto: boolean;
	onCerrar: () => void;
	preparar: Preparation;
}) {
	const { t } = useLang();
	const netRole = useNet((s) => s.papel);
	useEffect(() => {
		if (isOpen) void refreshNet();
	}, [isOpen]);

	return (
		<Dialog open={isOpen} onOpenChange={(v) => !v && onClose()}>
			<AdaptiveDialog className="max-w-xl">
				<DialogHeader>
					<DialogTitle className="flex items-center gap-1.5">
						<Icon icon="lucide:plug" className="size-4 text-primary" />
						{t("Jugar en red")}
					</DialogTitle>
					<DialogDescription>
						{t(
							"Sin servidor: quien crea la partida hace de anfitrión y pasa un código a los demás.",
						)}
					</DialogDescription>
				</DialogHeader>
				{netRole === null ? <JoinForm preparar={prepare} /> : <WaitingRoom preparar={prepare} />}
			</AdaptiveDialog>
		</Dialog>
	);
}

function JoinForm({ preparar: prepare }: { preparar: Preparation }) {
	const { t } = useLang();
	// Con una invitación de un amigo, su código ya puesto; como la persona ya pulsó «Unirse» en
	// la invitación, se une sola en cuanto hay deck (si no, el código queda puesto).
	const [fromInvite] = useState(() => useFriends.getState().unirse !== null);
	const [code, setCode] = useState(() => {
		const c = useFriends.getState().unirse ?? "";
		useFriends.getState().pedirUnirse(null);
		return c;
	});
	// «Invitar a una partida» desde Amigos sin partida: se crea en cuanto hay deck y, ya en la sala,
	// `InvitarAmigos` le manda la invitación.
	const inviteTo = useFriends((s) => s.invitarA);
	const invitedFriend = useFriends((s) => s.estado?.amigos.find((a) => a.clave === s.invitarA));
	const autoJoined = useRef(false);
	const [role, setRole] = useState<RolEnSala>("jugador");
	const job = useJob((s) => (s.actual?.tipo === "mesa" ? s.actual : null));
	const [busy, setBusy] = useState(false);
	const noDeck = !prepare.deckId || prepare.sinLista;

	const create = async () => {
		setBusy(true);
		await createGame(prepare.nombre, prepare.deckNombre);
		setBusy(false);
	};
	const clean = cleanDirectCode(code);
	const isCodeValid = clean.startsWith("PB1-") && clean.length > 8;
	const canJoin = isCodeValid && !(role === "jugador" && noDeck) && !busy && !job;
	const join = async () => {
		if (!canJoin) return;
		autoJoined.current = true;
		setBusy(true);
		await joinGame({
			codigo: clean,
			apodo: prepare.nombre,
			rol: role,
			deckId: role === "jugador" ? prepare.deckId : null,
			lista: role === "jugador" ? prepare.lista : null,
			formato: prepare.formato,
		});
		setBusy(false);
	};

	// Una sola vez: unirse por la invitación o crear para invitar, en cuanto el deck está listo.
	const ready = prepare.listo && !busy && !job;
	useEffect(() => {
		if (autoJoined.current || !ready || noDeck) return;
		if (fromInvite && isCodeValid) {
			autoJoined.current = true;
			void join();
		} else if (inviteTo && !fromInvite) {
			autoJoined.current = true;
			void create();
		}
	});

	return (
		<DialogCuerpo>
			{(fromInvite || inviteTo) && noDeck && (
				<p className="mb-2.5 rounded-lg border border-amber-500/60 p-2 text-xs">
					{fromInvite
						? t("Elige un deck en la lista para unirte a la partida.")
						: t("Elige un deck en la lista para crear la partida e invitar a {apodo}.", {
								apodo: invitedFriend ? friendName(invitedFriend) : "",
							})}
				</p>
			)}
			<div className="grid grid-cols-1 gap-2.5 min-[640px]:grid-cols-2">
				<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
					<h3 className="flex items-center gap-1.5 text-xs font-semibold">
						<Icon icon="game-icons:crown" className="size-3.5 text-primary" />
						{t("Crear una partida")}
					</h3>
					<p className="text-xs text-muted-foreground">
						{prepare.deckNombre
							? t("Juegas con «{deck}». Pasa el código a los demás.", { deck: prepare.deckNombre })
							: t("Elige antes un deck en la lista.")}
					</p>
					<Button className="mt-auto" disabled={noDeck || busy || !!job} onClick={create}>
						{busy && !job ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:play" className="size-4" />
						)}
						{t("Crear partida")}
					</Button>
				</section>
				<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
					<h3 className="flex items-center gap-1.5 text-xs font-semibold">
						<Icon icon="lucide:users" className="size-3.5 text-primary" />
						{t("Unirse con un código")}
					</h3>
					<Input
						value={code}
						onChange={(e) => setCode(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === "Enter") {
								e.preventDefault();
								void join();
							}
						}}
						placeholder="PB1-…"
						aria-label={t("Código de la partida")}
						className="h-7 font-mono text-xs"
						spellCheck={false}
						autoCapitalize="none"
						autoCorrect="off"
					/>
					{code.trim() !== "" && !isCodeValid && (
						<p className="text-[11px] text-amber-700 dark:text-amber-400">
							{t("Un código empieza por «PB1-»: pégalo entero, tal como te lo pasaron.")}
						</p>
					)}
					<SelectField<RolEnSala>
						valor={role}
						onChange={setRole}
						opciones={[
							{ valor: "jugador", etiqueta: t("Jugar") },
							{ valor: "espectador", etiqueta: t("Solo mirar") },
						]}
					/>
					<Button className="mt-auto" disabled={!canJoin} onClick={join}>
						{job || busy ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:plug" className="size-4" />
						)}
						{t("Unirse")}
					</Button>
				</section>
			</div>
		</DialogCuerpo>
	);
}

function WaitingRoom({ preparar: prepare }: { preparar: Preparation }) {
	const { t } = useLang();
	const netRole = useNet((s) => s.papel);
	const code = useNet((s) => s.codigo);
	const room = useNet((s) => s.sala);
	const job = useJob((s) => (s.actual?.tipo === "mesa" ? s.actual : null));
	const [copied, setCopied] = useState<"codigo" | "enlace" | null>(null);
	const isHost = netRole === "anfitrion";
	// El anfitrión solo dice con qué deck se le ve (lo prepara al empezar); un
	// invitado lo prepara y se lo manda al anfitrión.
	const applyDeck = useCallback(
		(e: AppliedChoice) => {
			if (isHost) void changeHostDeck(e.deckId);
			else void changeGuestDeck(e.deckId, e.lista, e.formato);
		},
		[isHost],
	);

	// Lo que decide el anfitrión: asientos (él, el primero), equipos y ajustes.
	const [settings, setSettings] = useState<LocalSettings>({
		...DEFAULT_LOCAL_SETTINGS,
		formato: prepare.formato,
	});
	// En red el campo de los demás va cerrado de fábrica (ver `Opciones`).
	const [protectedBattlefield, setProtectedBattlefield] = useState(true);
	const [ids, setIds] = useState<number[]>([HOST_ID]);
	const currentIds = useRef(ids);
	const [teams, setTeams] = useState<Record<number, number | null>>({});
	const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));

	// Quien llega se sienta al final; quien se va, se levanta.
	useEffect(() => {
		const r = syncSeats(currentIds.current, seatedIds(room));
		if (sameOrder(currentIds.current, r.ids)) return;
		currentIds.current = r.ids;
		setIds(r.ids);
		if (r.quitados.length) {
			setSettings((a) => r.quitados.reduce((x, i) => settingsAfterRemove(x, i), a));
		}
	}, [room]);

	const reorder = (order: number[]) => {
		const next = applyOrder(currentIds.current, order);
		currentIds.current = next;
		setIds(next);
		setSettings((a) => settingsAfterReorder(a, order));
	};
	const onRelease = (e: DragEndEvent) => {
		const from = Number(e.active.id);
		const a = e.over ? Number(e.over.id) : from;
		// El anfitrión se queda en el primer asiento.
		if (from === 0 || a === 0 || from === a) return;
		reorder(orderAfterMove(ids.length, from, a));
	};

	const canShare = useCanShare();
	// El enlace de la web (abre la app o lleva a descargarla) va sin las IP del anfitrión.
	const link = async () => (code ? call("deep_link_invitation", { code: code }) : null);
	const copy = async (what: "codigo" | "enlace") => {
		const text = what === "codigo" ? code : await link().catch(() => null);
		if (!text || !(await copyText(text))) return;
		setCopied(what);
		window.setTimeout(() => setCopied(null), 1500);
	};
	const share = async () => {
		const text = (await link().catch(() => null)) ?? code;
		if (text) await shareText(text);
	};

	const nameOf = (id: number) =>
		id === HOST_ID
			? prepare.nombre.trim() || t("Anfitrión")
			: room.find((j) => j.id === id)?.apodo || t("Jugador");
	const seats: LocalSeat[] = ids.map((id) => ({
		nombre: nameOf(id),
		deckId: id === HOST_ID ? (prepare.deckId ?? "") : "",
		equipo: teams[id] ?? null,
		lista: id === HOST_ID ? (prepare.lista ?? undefined) : undefined,
	}));
	const seatName = (i: number) => seats[i]?.nombre || `${t("Jugador")} ${i + 1}`;
	const problem = teamsProblem(seats, settings.modo);
	const byTeams = settings.modo === "equipos";

	const start = () => {
		const config = buildConfig(
			seats,
			settings,
			(n) => t("Equipo {n}", { n }),
			t("Contra el archienemigo"),
		);
		// Sin equipos valen las opciones que se eligieron al preparar la mesa.
		const base = settings.modo === "ninguno" ? prepare.opciones : config.opciones;
		if (base) config.opciones = { ...base, campoAjenoProtegido: protectedBattlefield };
		void startNetGame(config, ids.slice(1));
	};

	const withDeck = room.filter((j) => j.rol === "jugador" && j.deck).length;
	const seatedNow = new Set(ids);
	const apart = room.filter((j) => !seatedNow.has(j.id));
	return (
		<div className="flex min-h-0 flex-1 flex-col gap-2.5">
			{isHost && code && (
				<div className="flex flex-col gap-1.5">
					<span className="text-xs font-medium">{t("Código de la partida")}</span>
					<div className="flex items-start gap-1.5">
						<code className="max-h-24 flex-1 overflow-hidden rounded-md border bg-muted/40 p-1.5 font-mono text-[10px] break-all select-text">
							{code}
						</code>
						<Button size="sm" variant="outline" onClick={() => void copy("codigo")}>
							{copied === "codigo" ? (
								<Icon icon="lucide:check" className="size-3.5" />
							) : (
								<Icon icon="lucide:copy" className="size-3.5" />
							)}
							{copied === "codigo" ? t("Copiado") : t("Copiar")}
						</Button>
						{canShare ? (
							// El selector de apps de Android: el enlace, para mandarlo por mensajería.
							<Button size="sm" onClick={() => void share()}>
								<Icon icon="lucide:share-2" className="size-3.5" />
								{t("Compartir")}
							</Button>
						) : (
							<Button size="sm" variant="outline" onClick={() => void copy("enlace")}>
								{copied === "enlace" ? (
									<Icon icon="lucide:check" className="size-3.5" />
								) : (
									<Icon icon="lucide:link" className="size-3.5" />
								)}
								{copied === "enlace" ? t("Copiado") : t("Copiar enlace")}
							</Button>
						)}
					</div>
				</div>
			)}
			<DialogCuerpo>
				<div className="flex flex-col gap-2.5 p-1">
					{isHost && code && <InviteFriends codigo={code} />}
					<RoomChoice
						preparar={prepare}
						juega={netRole !== "espectador"}
						alNombre={changeNickname}
						aplicar={applyDeck}
					/>
					<div className="flex flex-col gap-1.5">
						<span className="text-xs font-medium">{t("En la sala")}</span>
						{isHost ? (
							<DndContext sensors={sensors} onDragEnd={onRelease}>
								<ul className="flex flex-col gap-1">
									{ids.map((id, i) => {
										const row = room.find((j) => j.id === id);
										const detail = id === HOST_ID ? (prepare.deckNombre ?? "") : (row?.deck ?? "");
										const content = (
											<>
												<span
													className="size-2.5 shrink-0 rounded-full"
													style={{ background: PLAYER_COLORS[i % PLAYER_COLORS.length] }}
												/>
												<span className="truncate text-xs font-medium">{nameOf(id)}</span>
												{id === HOST_ID && (
													<Icon icon="game-icons:crown" className="size-3.5 text-amber-500" />
												)}
												<span className="ml-auto truncate text-[11px] text-muted-foreground">
													{detail}
												</span>
												{byTeams && (
													<TeamSelector
														equipo={teams[id] ?? null}
														onChange={(e) => setTeams((x) => ({ ...x, [id]: e }))}
													/>
												)}
											</>
										);
										return id === HOST_ID ? (
											<li
												key={id}
												className="flex items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5 pl-9"
											>
												{content}
											</li>
										) : (
											<li key={id}>
												<SortableRow
													i={i}
													etiqueta={t("Mover a {jugador}", { jugador: nameOf(id) })}
													alMover={seatButtons(ids.length, i, reorder, 1)}
												>
													<div className="flex min-w-0 flex-1 items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5">
														{content}
													</div>
												</SortableRow>
											</li>
										);
									})}
								</ul>
							</DndContext>
						) : (
							<ul className="flex flex-col gap-1">
								{room.map((j, i) => (
									<RoomRow
										key={`${i}-${j.apodo}`}
										nombre={j.apodo || t("Jugador")}
										detalle={
											j.rol === "espectador" ? t("Mirando") : (j.deck ?? t("Preparando su deck…"))
										}
										color={j.rol === "jugador" ? PLAYER_COLORS[i % PLAYER_COLORS.length] : null}
										// El anfitrión va el primero.
										icono={
											i === 0 ? (
												<Icon icon="game-icons:crown" className="size-3.5 text-amber-500" />
											) : j.rol === "espectador" ? (
												<Icon icon="lucide:eye" className="size-3.5" />
											) : null
										}
									/>
								))}
							</ul>
						)}
						{isHost && apart.length > 0 && (
							<ul className="flex flex-col gap-1">
								{apart.map((j) => (
									<RoomRow
										key={j.id}
										nombre={j.apodo || t("Jugador")}
										detalle={
											j.rol === "espectador" ? t("Mirando") : (j.deck ?? t("Preparando su deck…"))
										}
										color={null}
										icono={
											j.rol === "espectador" ? (
												<Icon icon="lucide:eye" className="size-3.5" />
											) : null
										}
									/>
								))}
							</ul>
						)}
						{room.length <= 1 && (
							<p className="p-2.5 text-center text-xs text-muted-foreground">
								{t("Todavía no ha llegado nadie.")}
							</p>
						)}
					</div>
					{isHost && (
						<>
							{ids.length > 2 && (
								<div className="flex items-center gap-2">
									<Button
										size="sm"
										variant="outline"
										onClick={() => reorder([0, ...randomOrder(ids.length - 1).map((i) => i + 1)])}
									>
										<Icon icon="lucide:shuffle" className="size-3.5" />
										{t("Mezclar los asientos")}
									</Button>
									<span className="text-[11px] text-muted-foreground">
										{t("Tú, el anfitrión, te quedas en el primer asiento.")}
									</span>
								</div>
							)}
							<GameSettings
								ajustes={settings}
								onChange={(c) => setSettings((a) => ({ ...a, ...c }))}
								formato={prepare.formato}
								asientos={ids.length}
								nombreDeAsiento={seatName}
							/>
							<StartingPlayerRow
								ajustes={settings}
								onChange={(c) => setSettings((a) => ({ ...a, ...c }))}
								asientos={ids.length}
								nombreDeAsiento={seatName}
							/>
							<SwitchRow
								etiqueta={t("Proteger el campo de los demás")}
								ayuda={t(
									"Solo tocas lo que controlas en el campo; lo de otro se coge con «Tomar el control». Cementerio, exilio y pila siguen abiertos.",
								)}
								valor={protectedBattlefield}
								onChange={setProtectedBattlefield}
							/>
							<TeamsWarning asientos={seats} modo={settings.modo} />
						</>
					)}
				</div>
			</DialogCuerpo>
			{isHost ? (
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Quien no haya mandado su deck al empezar se queda fuera; los que miran, siguen mirando.",
					)}
				</p>
			) : (
				<p className="flex items-center gap-1.5 text-xs text-muted-foreground">
					<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
					{t("Esperando a que el anfitrión empiece…")}
				</p>
			)}
			<div className="flex flex-wrap justify-end gap-2.5">
				<Button variant="outline" onClick={() => void leaveNet()}>
					<Icon icon="lucide:log-out" className="size-4" />
					{isHost ? t("Cerrar la partida") : t("Salir")}
				</Button>
				{isHost && (
					<Button
						disabled={!prepare.deckId || prepare.sinLista || !!job || problem !== null}
						onClick={start}
					>
						{job ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:play" className="size-4" />
						)}
						{withDeck <= 1 ? t("Empezar (solo tú)") : t("Empezar ({n} jugadores)", { n: withDeck })}
					</Button>
				)}
			</div>
		</div>
	);
}

function RoomRow({
	nombre: name,
	detalle: detail,
	color,
	icono: icon,
}: {
	nombre: string;
	detalle: string;
	color: string | null;
	icono: React.ReactNode;
}) {
	return (
		<li className="flex items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5">
			<span
				className="size-2.5 shrink-0 rounded-full"
				style={{ background: color ?? "var(--muted-foreground)" }}
			/>
			<span className="truncate text-xs font-medium">{name}</span>
			{icon}
			<span className="ml-auto truncate text-[11px] text-muted-foreground">{detail}</span>
		</li>
	);
}
