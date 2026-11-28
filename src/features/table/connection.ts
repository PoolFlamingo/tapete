import { Channel } from "@tauri-apps/api/core";
import { toast } from "sonner";
import type { TableConfig } from "@/bindings/TableConfig";
import type { TableMessage } from "@/bindings/TableMessage";
import type { TableView } from "@/bindings/TableView";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useChat } from "@/stores/chat-store";
import { useJob } from "@/stores/job-store";
import { useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useDice } from "./dice/queue";
import { reactInReplay, reactToEvent } from "./event-reactions";
import { preload } from "./preload";
import type { Sector } from "./roulette/math";
import {
	close as cerrarRuleta,
	needsRoulette,
	startSpin,
	stop,
	useRoulette,
} from "./roulette/state";
import { useScreen } from "./screen";

/**
 * **La pantalla y la partida de Rust.** Se suscribe por un canal
 * (`tauri::ipc::Channel`, en orden): llega la vista entera y luego un parche
 * por evento. Si un parche no sigue al anterior, se pide la vista.
 */
let channel: Channel<TableMessage> | null = null;

export async function requestView() {
	try {
		useTable.getState().recibirVista(await call("table_view"));
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
	}
}

/**
 * Mientras se precargan las imágenes de la primera vista, lo que llega espera
 * aquí y luego se aplica en orden (un parche nunca se adelanta a su vista).
 */
let queued: TableMessage[] | null = null;

/**
 * El invitado se entera de que la partida empieza por un aviso, sin haber lanzado
 * nada: su ruleta sale cuando llega la vista. Se apunta aquí para no confundir esa
 * primera vista con la de retomar una partida guardada.
 */
let startsOnline = false;

export function awaitStartingPick() {
	startsOnline = true;
}

const sectorsFrom = (v: TableView): Sector[] =>
	v.jugadores.map((j) => ({ id: j.id, nombre: j.nombre, color: j.color }));

const isMine = (v: TableView) => {
	const netRole = useNet.getState().papel;
	return netRole !== null && netRole !== "espectador" && v.yo === v.general.turno.primero;
};

/** ¿Lo ha sorteado el motor? Si se eligió a mano o empieza quien perdió, no hay nada que sortear. */
async function wasStartingPicked(): Promise<boolean> {
	try {
		return !(await call("table_match")).empieza;
	} catch {
		return true; // quien solo mira no tiene encuentro
	}
}

/** Enseña la ruleta de la primera vista, si toca. Se cumple cuando ya se ha visto. */
async function startingPickFromFirstView(v: TableView): Promise<void> {
	const spinning = useRoulette.getState().giro !== null;
	const online = startsOnline;
	startsOnline = false;
	if (!needsRoulette(v) || (!spinning && !(online && (await wasStartingPicked())))) {
		cerrarRuleta();
		return;
	}
	await stop(v.general.turno.primero, sectorsFrom(v), isMine(v));
}

/** «Otra partida» o la siguiente de un encuentro: no carga nada, pero también se sortea. */
async function startingPickFromNewGame(v: TableView) {
	if (!needsRoulette(v) || !(await wasStartingPicked())) return;
	await stop(v.general.turno.primero, sectorsFrom(v), isMine(v));
	cerrarRuleta();
}

function onMessage(m: TableMessage) {
	if (queued) {
		queued.push(m);
		return;
	}
	// La primera vista (abrir la mesa): antes de enseñarla, sus imágenes y quién empieza.
	if (m.tipo === "vista" && !useTable.getState().activa) {
		queued = [];
		void Promise.all([preload(m.vista), startingPickFromFirstView(m.vista)]).finally(() => {
			const loadingSamples = queued ?? [];
			queued = null;
			apply(m);
			cerrarRuleta();
			for (const x of loadingSamples) onMessage(x);
		});
		return;
	}
	apply(m);
}

function apply(m: TableMessage) {
	const s = useTable.getState();
	switch (m.tipo) {
		case "vista": {
			const before = s.registro;
			s.recibirVista(m.vista, m.registro);
			reactInReplay(before);
			if (m.nueva && !useReplay.getState().activa) void startingPickFromNewGame(m.vista);
			break;
		}
		case "parche":
			if (!s.recibirParche(m.parche, m.evento)) void requestView();
			// Las tiradas, a la capa de los dados.
			useDice.getState().encolar(m.evento);
			reactToEvent(m.evento);
			break;
		case "cerrada":
			channel = null;
			queued = null;
			s.cerrar();
			useReplay.getState().poner(null);
			useChat.getState().limpiar();
			break;
		// En red: el anfitrión no hizo algo que se pidió desde aquí.
		case "rechazo":
			useLive.getState().olvidarSoltadas();
			useScreen.getState().setArrastre(null);
			if (m.motivo === "SinPermiso") break; // tocar lo de otro no hace nada, sin aviso
			toast.error(
				errorMessage({ code: "Rejected", params: { motivo: m.motivo } }, standaloneTranslation),
			);
			break;
	}
}

/** Se suscribe a la partida abierta (si la hay). */
export async function subscribe(): Promise<boolean> {
	const c = new Channel<TableMessage>();
	c.onmessage = onMessage;
	channel = c;
	try {
		await call("table_subscribe", { channel: c });
		return true;
	} catch {
		channel = null;
		return false;
	}
}

/** ¿Hay un canal abierto? (para no suscribirse dos veces). */
export function isSubscribed(): boolean {
	return channel !== null;
}

/** El texto de la barra de trabajos al preparar los decks. */
const PREPARING = markForTranslation("Setting up the table…");

/**
 * Lanza un trabajo de la mesa (preparar los decks) con el progreso en la
 * barra de trabajos y, al acabar bien, `despues` (de fábrica, suscribirse a
 * la partida abierta).
 */
export async function withProgress(
	launch: () => Promise<number>,
	after: () => Promise<boolean> = subscribe,
): Promise<boolean> {
	const phase = standaloneTranslation(PREPARING);
	useJob.getState().empezar("mesa", phase);
	try {
		const job = await runJob("mesa://progress", "mesa://done", launch, (p) => {
			// Todo el progreso en una escala de 0 a 1000 (varios decks).
			const progress = p.total > 0 ? (p.mazo + p.hechas / p.total) / Math.max(1, p.mazos) : 0;
			useJob.getState().avanzar(phase, Math.round(progress * 1000), 1000);
		});
		useJob.getState().setId(job.jobId);
		const end = await job.fin;
		if (end.error) {
			toast.error(errorMessage(end.error, standaloneTranslation));
			return false;
		}
		return await after();
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	} finally {
		useJob.getState().terminar();
	}
}

/**
 * Prepara una partida nueva: si quién empieza se va a sortear, la ruleta gira
 * mientras tanto (el orden de los asientos es el de `config`). Si algo falla, se quita.
 */
export async function withRoulette(
	config: TableConfig,
	prepare: () => Promise<boolean>,
): Promise<boolean> {
	if (config.primero == null) {
		startSpin(config.jugadores.map((j, id) => ({ id, nombre: j.nombre, color: j.color })));
	}
	const ok = await prepare();
	if (!ok) cerrarRuleta();
	return ok;
}

export function start(config: TableConfig): Promise<boolean> {
	return withRoulette(config, () => withProgress(() => call("table_start", { config })));
}

export function resumeGame(): Promise<boolean> {
	return withProgress(() => call("table_resume"));
}

/** Sale de la mesa: guardando la partida para seguirla luego, o terminándola. */
export async function leave(save = false) {
	await call("table_leave", { save: save });
	channel = null;
	useTable.getState().cerrar();
	useReplay.getState().poner(null);
	useChat.getState().limpiar();
	// En red, salir de la mesa es salir de la partida (Rust ya la dejó).
	useNet.getState().olvidar();
}

/** Guarda la partida en su fichero (al cambiar de pantalla o cerrar). */
export async function save() {
	if (!useTable.getState().activa) return;
	try {
		await call("table_save");
	} catch {
		/* se vuelve a intentar al cerrar */
	}
}
