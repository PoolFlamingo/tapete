import { DndContext, type DragEndEvent, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import { useCallback, useEffect, useRef, useState } from "react";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import type { Options } from "@/bindings/Options";
import type { RolEnSala } from "@/bindings/RolEnSala";
import { FilaInterruptor, Selector } from "@/components/campos";
import { DialogoAdaptable } from "@/components/dialogo-adaptable";
import { Icono } from "@/components/icono";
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
import { nombreAmigo, useAmigos } from "@/stores/amigos-store";
import { useRed } from "@/stores/red-store";
import { useTrabajo } from "@/stores/trabajo-store";
import {
	AjustesDePartida,
	AvisoDeEquipos,
	FilaEmpieza,
	FilaOrdenable,
	SelectorDeEquipo,
} from "../ajustes-partida";
import { botonesDeAsiento } from "../asientos-botones";
import { COLORES_JUGADOR } from "../colores";
import { compartirTexto, copiarTexto, usePuedeCompartir } from "../compartir";
import {
	AJUSTES_LOCALES,
	type AjustesLocal,
	type AsientoLocal,
	ajustesTrasOrden,
	ajustesTrasQuitar,
	aplicarOrden,
	construirConfig,
	ordenAlAzar,
	ordenTrasMover,
	problemaDeEquipos,
} from "../config-local";
import { ID_ANFITRION, mismoOrden, sentados, sincronizarAsientos } from "../config-sala";
import { limpiarCodigoDirecto } from "./codigo";
import {
	cambiarApodo,
	cambiarDeckAnfitrion,
	cambiarDeckInvitado,
	crearPartida,
	empezarRed,
	refrescarRed,
	salirDeRed,
	unirsePartida,
} from "./conexion-red";
import { type EleccionAplicada, EleccionEnSala } from "./eleccion-en-sala";
import { InvitarAmigos } from "./invitar-amigos";

/** Lo que trae la entrada de la mesa: el deck elegido y sus opciones. */
export type Preparacion = {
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
export function RedDialog({
	abierto,
	onCerrar,
	preparar,
}: {
	abierto: boolean;
	onCerrar: () => void;
	preparar: Preparacion;
}) {
	const { t } = useLang();
	const papel = useRed((s) => s.papel);
	useEffect(() => {
		if (abierto) void refrescarRed();
	}, [abierto]);

	return (
		<Dialog open={abierto} onOpenChange={(v) => !v && onCerrar()}>
			<DialogoAdaptable className="max-w-xl">
				<DialogHeader>
					<DialogTitle className="flex items-center gap-1.5">
						<Icono icon="lucide:plug" className="size-4 text-primary" />
						{t("Jugar en red")}
					</DialogTitle>
					<DialogDescription>
						{t(
							"Sin servidor: quien crea la partida hace de anfitrión y pasa un código a los demás.",
						)}
					</DialogDescription>
				</DialogHeader>
				{papel === null ? <Entrar preparar={preparar} /> : <SalaDeEspera preparar={preparar} />}
			</DialogoAdaptable>
		</Dialog>
	);
}

function Entrar({ preparar }: { preparar: Preparacion }) {
	const { t } = useLang();
	// Con una invitación de un amigo, su código ya puesto; como la persona ya pulsó «Unirse» en
	// la invitación, se une sola en cuanto hay deck (si no, el código queda puesto).
	const [desdeInvitacion] = useState(() => useAmigos.getState().unirse !== null);
	const [codigo, setCodigo] = useState(() => {
		const c = useAmigos.getState().unirse ?? "";
		useAmigos.getState().pedirUnirse(null);
		return c;
	});
	// «Invitar a una partida» desde Amigos sin partida: se crea en cuanto hay deck y, ya en la sala,
	// `InvitarAmigos` le manda la invitación.
	const invitarA = useAmigos((s) => s.invitarA);
	const amigoInvitado = useAmigos((s) => s.estado?.amigos.find((a) => a.clave === s.invitarA));
	const automatico = useRef(false);
	const [rol, setRol] = useState<RolEnSala>("jugador");
	const trabajo = useTrabajo((s) => (s.actual?.tipo === "mesa" ? s.actual : null));
	const [ocupado, setOcupado] = useState(false);
	const sinDeck = !preparar.deckId || preparar.sinLista;

	const crear = async () => {
		setOcupado(true);
		await crearPartida(preparar.nombre, preparar.deckNombre);
		setOcupado(false);
	};
	const limpio = limpiarCodigoDirecto(codigo);
	const codigoValido = limpio.startsWith("PB1-") && limpio.length > 8;
	const puedeUnirse = codigoValido && !(rol === "jugador" && sinDeck) && !ocupado && !trabajo;
	const unirse = async () => {
		if (!puedeUnirse) return;
		automatico.current = true;
		setOcupado(true);
		await unirsePartida({
			codigo: limpio,
			apodo: preparar.nombre,
			rol,
			deckId: rol === "jugador" ? preparar.deckId : null,
			lista: rol === "jugador" ? preparar.lista : null,
			formato: preparar.formato,
		});
		setOcupado(false);
	};

	// Una sola vez: unirse por la invitación o crear para invitar, en cuanto el deck está listo.
	const listo = preparar.listo && !ocupado && !trabajo;
	useEffect(() => {
		if (automatico.current || !listo || sinDeck) return;
		if (desdeInvitacion && codigoValido) {
			automatico.current = true;
			void unirse();
		} else if (invitarA && !desdeInvitacion) {
			automatico.current = true;
			void crear();
		}
	});

	return (
		<DialogCuerpo>
			{(desdeInvitacion || invitarA) && sinDeck && (
				<p className="mb-2.5 rounded-lg border border-amber-500/60 p-2 text-xs">
					{desdeInvitacion
						? t("Elige un deck en la lista para unirte a la partida.")
						: t("Elige un deck en la lista para crear la partida e invitar a {apodo}.", {
								apodo: amigoInvitado ? nombreAmigo(amigoInvitado) : "",
							})}
				</p>
			)}
			<div className="grid grid-cols-1 gap-2.5 min-[640px]:grid-cols-2">
				<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
					<h3 className="flex items-center gap-1.5 text-xs font-semibold">
						<Icono icon="game-icons:crown" className="size-3.5 text-primary" />
						{t("Crear una partida")}
					</h3>
					<p className="text-xs text-muted-foreground">
						{preparar.deckNombre
							? t("Juegas con «{deck}». Pasa el código a los demás.", { deck: preparar.deckNombre })
							: t("Elige antes un deck en la lista.")}
					</p>
					<Button className="mt-auto" disabled={sinDeck || ocupado || !!trabajo} onClick={crear}>
						{ocupado && !trabajo ? (
							<Icono icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icono icon="lucide:play" className="size-4" />
						)}
						{t("Crear partida")}
					</Button>
				</section>
				<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
					<h3 className="flex items-center gap-1.5 text-xs font-semibold">
						<Icono icon="lucide:users" className="size-3.5 text-primary" />
						{t("Unirse con un código")}
					</h3>
					<Input
						value={codigo}
						onChange={(e) => setCodigo(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === "Enter") {
								e.preventDefault();
								void unirse();
							}
						}}
						placeholder="PB1-…"
						aria-label={t("Código de la partida")}
						className="h-7 font-mono text-xs"
						spellCheck={false}
						autoCapitalize="none"
						autoCorrect="off"
					/>
					{codigo.trim() !== "" && !codigoValido && (
						<p className="text-[11px] text-amber-700 dark:text-amber-400">
							{t("Un código empieza por «PB1-»: pégalo entero, tal como te lo pasaron.")}
						</p>
					)}
					<Selector<RolEnSala>
						valor={rol}
						onChange={setRol}
						opciones={[
							{ valor: "jugador", etiqueta: t("Jugar") },
							{ valor: "espectador", etiqueta: t("Solo mirar") },
						]}
					/>
					<Button className="mt-auto" disabled={!puedeUnirse} onClick={unirse}>
						{trabajo || ocupado ? (
							<Icono icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icono icon="lucide:plug" className="size-4" />
						)}
						{t("Unirse")}
					</Button>
				</section>
			</div>
		</DialogCuerpo>
	);
}

function SalaDeEspera({ preparar }: { preparar: Preparacion }) {
	const { t } = useLang();
	const papel = useRed((s) => s.papel);
	const codigo = useRed((s) => s.codigo);
	const sala = useRed((s) => s.sala);
	const trabajo = useTrabajo((s) => (s.actual?.tipo === "mesa" ? s.actual : null));
	const [copiado, setCopiado] = useState<"codigo" | "enlace" | null>(null);
	const anfitrion = papel === "anfitrion";
	// El anfitrión solo dice con qué deck se le ve (lo prepara al empezar); un
	// invitado lo prepara y se lo manda al anfitrión.
	const aplicarDeck = useCallback(
		(e: EleccionAplicada) => {
			if (anfitrion) void cambiarDeckAnfitrion(e.deckId);
			else void cambiarDeckInvitado(e.deckId, e.lista, e.formato);
		},
		[anfitrion],
	);

	// Lo que decide el anfitrión: asientos (él, el primero), equipos y ajustes.
	const [ajustes, setAjustes] = useState<AjustesLocal>({
		...AJUSTES_LOCALES,
		formato: preparar.formato,
	});
	// En red el campo de los demás va cerrado de fábrica (ver `Opciones`).
	const [campoProtegido, setCampoProtegido] = useState(true);
	const [ids, setIds] = useState<number[]>([ID_ANFITRION]);
	const idsActuales = useRef(ids);
	const [equipos, setEquipos] = useState<Record<number, number | null>>({});
	const sensores = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));

	// Quien llega se sienta al final; quien se va, se levanta.
	useEffect(() => {
		const r = sincronizarAsientos(idsActuales.current, sentados(sala));
		if (mismoOrden(idsActuales.current, r.ids)) return;
		idsActuales.current = r.ids;
		setIds(r.ids);
		if (r.quitados.length) {
			setAjustes((a) => r.quitados.reduce((x, i) => ajustesTrasQuitar(x, i), a));
		}
	}, [sala]);

	const reordenar = (orden: number[]) => {
		const nuevo = aplicarOrden(idsActuales.current, orden);
		idsActuales.current = nuevo;
		setIds(nuevo);
		setAjustes((a) => ajustesTrasOrden(a, orden));
	};
	const alSoltar = (e: DragEndEvent) => {
		const de = Number(e.active.id);
		const a = e.over ? Number(e.over.id) : de;
		// El anfitrión se queda en el primer asiento.
		if (de === 0 || a === 0 || de === a) return;
		reordenar(ordenTrasMover(ids.length, de, a));
	};

	const puedeCompartir = usePuedeCompartir();
	// El enlace de la web (abre la app o lleva a descargarla) va sin las IP del anfitrión.
	const enlace = async () => (codigo ? call("deep_link_invitation", { code: codigo }) : null);
	const copiar = async (que: "codigo" | "enlace") => {
		const texto = que === "codigo" ? codigo : await enlace().catch(() => null);
		if (!texto || !(await copiarTexto(texto))) return;
		setCopiado(que);
		window.setTimeout(() => setCopiado(null), 1500);
	};
	const compartir = async () => {
		const texto = (await enlace().catch(() => null)) ?? codigo;
		if (texto) await compartirTexto(texto);
	};

	const nombreDe = (id: number) =>
		id === ID_ANFITRION
			? preparar.nombre.trim() || t("Anfitrión")
			: sala.find((j) => j.id === id)?.apodo || t("Jugador");
	const asientos: AsientoLocal[] = ids.map((id) => ({
		nombre: nombreDe(id),
		deckId: id === ID_ANFITRION ? (preparar.deckId ?? "") : "",
		equipo: equipos[id] ?? null,
		lista: id === ID_ANFITRION ? (preparar.lista ?? undefined) : undefined,
	}));
	const nombreDeAsiento = (i: number) => asientos[i]?.nombre || `${t("Jugador")} ${i + 1}`;
	const problema = problemaDeEquipos(asientos, ajustes.modo);
	const porEquipos = ajustes.modo === "equipos";

	const empezar = () => {
		const config = construirConfig(
			asientos,
			ajustes,
			(n) => t("Equipo {n}", { n }),
			t("Contra el archienemigo"),
		);
		// Sin equipos valen las opciones que se eligieron al preparar la mesa.
		const base = ajustes.modo === "ninguno" ? preparar.opciones : config.opciones;
		if (base) config.opciones = { ...base, campoAjenoProtegido: campoProtegido };
		void empezarRed(config, ids.slice(1));
	};

	const conDeck = sala.filter((j) => j.rol === "jugador" && j.deck).length;
	const sentadosAhora = new Set(ids);
	const aparte = sala.filter((j) => !sentadosAhora.has(j.id));
	return (
		<div className="flex min-h-0 flex-1 flex-col gap-2.5">
			{anfitrion && codigo && (
				<div className="flex flex-col gap-1.5">
					<span className="text-xs font-medium">{t("Código de la partida")}</span>
					<div className="flex items-start gap-1.5">
						<code className="max-h-24 flex-1 overflow-hidden rounded-md border bg-muted/40 p-1.5 font-mono text-[10px] break-all select-text">
							{codigo}
						</code>
						<Button size="sm" variant="outline" onClick={() => void copiar("codigo")}>
							{copiado === "codigo" ? (
								<Icono icon="lucide:check" className="size-3.5" />
							) : (
								<Icono icon="lucide:copy" className="size-3.5" />
							)}
							{copiado === "codigo" ? t("Copiado") : t("Copiar")}
						</Button>
						{puedeCompartir ? (
							// El selector de apps de Android: el enlace, para mandarlo por mensajería.
							<Button size="sm" onClick={() => void compartir()}>
								<Icono icon="lucide:share-2" className="size-3.5" />
								{t("Compartir")}
							</Button>
						) : (
							<Button size="sm" variant="outline" onClick={() => void copiar("enlace")}>
								{copiado === "enlace" ? (
									<Icono icon="lucide:check" className="size-3.5" />
								) : (
									<Icono icon="lucide:link" className="size-3.5" />
								)}
								{copiado === "enlace" ? t("Copiado") : t("Copiar enlace")}
							</Button>
						)}
					</div>
				</div>
			)}
			<DialogCuerpo>
				<div className="flex flex-col gap-2.5 p-1">
					{anfitrion && codigo && <InvitarAmigos codigo={codigo} />}
					<EleccionEnSala
						preparar={preparar}
						juega={papel !== "espectador"}
						alNombre={cambiarApodo}
						aplicar={aplicarDeck}
					/>
					<div className="flex flex-col gap-1.5">
						<span className="text-xs font-medium">{t("En la sala")}</span>
						{anfitrion ? (
							<DndContext sensors={sensores} onDragEnd={alSoltar}>
								<ul className="flex flex-col gap-1">
									{ids.map((id, i) => {
										const fila = sala.find((j) => j.id === id);
										const detalle =
											id === ID_ANFITRION ? (preparar.deckNombre ?? "") : (fila?.deck ?? "");
										const contenido = (
											<>
												<span
													className="size-2.5 shrink-0 rounded-full"
													style={{ background: COLORES_JUGADOR[i % COLORES_JUGADOR.length] }}
												/>
												<span className="truncate text-xs font-medium">{nombreDe(id)}</span>
												{id === ID_ANFITRION && (
													<Icono icon="game-icons:crown" className="size-3.5 text-amber-500" />
												)}
												<span className="ml-auto truncate text-[11px] text-muted-foreground">
													{detalle}
												</span>
												{porEquipos && (
													<SelectorDeEquipo
														equipo={equipos[id] ?? null}
														onChange={(e) => setEquipos((x) => ({ ...x, [id]: e }))}
													/>
												)}
											</>
										);
										return id === ID_ANFITRION ? (
											<li
												key={id}
												className="flex items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5 pl-9"
											>
												{contenido}
											</li>
										) : (
											<li key={id}>
												<FilaOrdenable
													i={i}
													etiqueta={t("Mover a {jugador}", { jugador: nombreDe(id) })}
													alMover={botonesDeAsiento(ids.length, i, reordenar, 1)}
												>
													<div className="flex min-w-0 flex-1 items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5">
														{contenido}
													</div>
												</FilaOrdenable>
											</li>
										);
									})}
								</ul>
							</DndContext>
						) : (
							<ul className="flex flex-col gap-1">
								{sala.map((j, i) => (
									<FilaSala
										key={`${i}-${j.apodo}`}
										nombre={j.apodo || t("Jugador")}
										detalle={
											j.rol === "espectador" ? t("Mirando") : (j.deck ?? t("Preparando su deck…"))
										}
										color={j.rol === "jugador" ? COLORES_JUGADOR[i % COLORES_JUGADOR.length] : null}
										// El anfitrión va el primero.
										icono={
											i === 0 ? (
												<Icono icon="game-icons:crown" className="size-3.5 text-amber-500" />
											) : j.rol === "espectador" ? (
												<Icono icon="lucide:eye" className="size-3.5" />
											) : null
										}
									/>
								))}
							</ul>
						)}
						{anfitrion && aparte.length > 0 && (
							<ul className="flex flex-col gap-1">
								{aparte.map((j) => (
									<FilaSala
										key={j.id}
										nombre={j.apodo || t("Jugador")}
										detalle={
											j.rol === "espectador" ? t("Mirando") : (j.deck ?? t("Preparando su deck…"))
										}
										color={null}
										icono={
											j.rol === "espectador" ? (
												<Icono icon="lucide:eye" className="size-3.5" />
											) : null
										}
									/>
								))}
							</ul>
						)}
						{sala.length <= 1 && (
							<p className="p-2.5 text-center text-xs text-muted-foreground">
								{t("Todavía no ha llegado nadie.")}
							</p>
						)}
					</div>
					{anfitrion && (
						<>
							{ids.length > 2 && (
								<div className="flex items-center gap-2">
									<Button
										size="sm"
										variant="outline"
										onClick={() => reordenar([0, ...ordenAlAzar(ids.length - 1).map((i) => i + 1)])}
									>
										<Icono icon="lucide:shuffle" className="size-3.5" />
										{t("Mezclar los asientos")}
									</Button>
									<span className="text-[11px] text-muted-foreground">
										{t("Tú, el anfitrión, te quedas en el primer asiento.")}
									</span>
								</div>
							)}
							<AjustesDePartida
								ajustes={ajustes}
								onChange={(c) => setAjustes((a) => ({ ...a, ...c }))}
								formato={preparar.formato}
								asientos={ids.length}
								nombreDeAsiento={nombreDeAsiento}
							/>
							<FilaEmpieza
								ajustes={ajustes}
								onChange={(c) => setAjustes((a) => ({ ...a, ...c }))}
								asientos={ids.length}
								nombreDeAsiento={nombreDeAsiento}
							/>
							<FilaInterruptor
								etiqueta={t("Proteger el campo de los demás")}
								ayuda={t(
									"Solo tocas lo que controlas en el campo; lo de otro se coge con «Tomar el control». Cementerio, exilio y pila siguen abiertos.",
								)}
								valor={campoProtegido}
								onChange={setCampoProtegido}
							/>
							<AvisoDeEquipos asientos={asientos} modo={ajustes.modo} />
						</>
					)}
				</div>
			</DialogCuerpo>
			{anfitrion ? (
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Quien no haya mandado su deck al empezar se queda fuera; los que miran, siguen mirando.",
					)}
				</p>
			) : (
				<p className="flex items-center gap-1.5 text-xs text-muted-foreground">
					<Icono icon="lucide:loader-2" className="size-3.5 animate-spin" />
					{t("Esperando a que el anfitrión empiece…")}
				</p>
			)}
			<div className="flex flex-wrap justify-end gap-2.5">
				<Button variant="outline" onClick={() => void salirDeRed()}>
					<Icono icon="lucide:log-out" className="size-4" />
					{anfitrion ? t("Cerrar la partida") : t("Salir")}
				</Button>
				{anfitrion && (
					<Button
						disabled={!preparar.deckId || preparar.sinLista || !!trabajo || problema !== null}
						onClick={empezar}
					>
						{trabajo ? (
							<Icono icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icono icon="lucide:play" className="size-4" />
						)}
						{conDeck <= 1 ? t("Empezar (solo tú)") : t("Empezar ({n} jugadores)", { n: conDeck })}
					</Button>
				)}
			</div>
		</div>
	);
}

function FilaSala({
	nombre,
	detalle,
	color,
	icono,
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
			<span className="truncate text-xs font-medium">{nombre}</span>
			{icono}
			<span className="ml-auto truncate text-[11px] text-muted-foreground">{detalle}</span>
		</li>
	);
}
