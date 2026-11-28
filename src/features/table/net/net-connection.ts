import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { toast } from "sonner";
import type { Format } from "@/bindings/Format";
import type { JoinRequest } from "@/bindings/JoinRequest";
import type { NetNotice } from "@/bindings/NetNotice";
import type { TableConfig } from "@/bindings/TableConfig";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { type Origin, originOf, useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import {
	awaitStartingPick,
	isSubscribed,
	subscribe,
	withProgress,
	withRoulette,
} from "../connection";
import { markDragged } from "../flip";

/**
 * **La partida en red desde la pantalla** (código directo, Fase E): crear
 * una y dar el código, unirse con uno, empezar y salir. Rust avisa por
 * `red://aviso` de la sala, de que empieza y de la conexión; aquí se
 * escucha desde el primer uso hasta que se cierra la app.
 */
let listening: Promise<UnlistenFn> | null = null;

export function startListening(): Promise<UnlistenFn> {
	listening ??= listen<NetNotice>("red://aviso", (e) => onNetNotice(e.payload));
	return listening;
}

/** Lo que dura «volviendo» tras volver de segundo plano, en ms. */
export const REJOIN_MS = 20_000;

/**
 * Al volver de segundo plano (Android congela la app y corta sus conexiones),
 * la partida en red se reconecta sola. Hasta que lo haga, la pantalla lo
 * cuenta como «reconectando» y no como una conexión perdida, y se pone al día
 * con lo que tenga Rust. Se escucha una vez, desde que se abre la pestaña.
 */
let rejoinListener: Promise<UnlistenFn> | null = null;

export function listenRejoin(): Promise<UnlistenFn> {
	rejoinListener ??= listen("ciclo://vuelta", () => {
		if (useNet.getState().papel !== null) {
			useNet.getState().poner({ volviendoHasta: Date.now() + REJOIN_MS });
			void refreshNet();
		}
	});
	return rejoinListener;
}

function onNetNotice(a: NetNotice) {
	const r = useNet.getState();
	switch (a.tipo) {
		case "sala":
			r.poner({ sala: a.jugadores });
			break;
		case "empezada":
			r.poner({ empezada: true, conexion: "conectada", intento: 0 });
			if (!isSubscribed()) {
				awaitStartingPick();
				void subscribe();
			}
			break;
		case "reconectando":
			r.poner({ conexion: "reconectando", intento: a.intento });
			break;
		case "conectada":
			r.poner({ conexion: "conectada", intento: 0, candidato: null });
			break;
		case "buscandoAnfitrion":
			r.poner({ conexion: "buscando", candidato: a.candidato });
			break;
		case "nuevoAnfitrion":
			r.poner({ conexion: "conectada", intento: 0, candidato: null });
			toast(
				a.soyYo
					? standaloneTranslation(
							markForTranslation("Ahora eres el anfitrión: la partida sigue con tu copia."),
						)
					: standaloneTranslation(markForTranslation("{nombre} es el nuevo anfitrión."), {
							nombre: useTable.getState().jugadores[a.jugador]?.nombre ?? "?",
						}),
			);
			// El papel (y el código, si ahora es el anfitrión) cambian.
			void refreshNet();
			break;
		case "mayoria":
			r.poner({
				mayoria: { activa: a.activa, conectados: a.conectados, total: a.total },
			});
			break;
		case "perdida":
			r.poner({ conexion: "perdida" });
			break;
		case "enlaces":
			r.poner({ desfaseMs: a.desfaseMs, enlaces: a.filas });
			break;
		case "ausentes":
			r.poner({ ausentes: a.filas.map((f) => ({ ...f, visto: Date.now() })) });
			break;
		case "fantasma":
			if (useUi.getState().mesa.movimientoEnVivo) {
				const cards = a.carta === null ? [] : [a.carta, ...a.mas];
				// Dónde está ahora cada una: si ya se movió, no se oculta su sitio de antes.
				const table = useTable.getState().cartas;
				const origins: Record<number, Origin> = {};
				for (const id of cards) {
					const c = table[id];
					if (c) origins[id] = originOf(c);
				}
				// Ya se vieron ir a su sitio: al llegar el movimiento no se animan otra vez.
				markDragged(cards);
				useLive
					.getState()
					.fantasma(
						a.jugador,
						{ tablero: a.tablero, carta: a.carta, mas: a.mas, x: a.x, y: a.y },
						performance.now(),
						origins,
					);
			}
			break;
		case "senal":
			useLive.getState().senal(a.jugador, a.carta, a.a, performance.now());
			break;
		case "cerrada":
			toast(standaloneTranslation(markForTranslation("El anfitrión ha cerrado la partida.")));
			void leaveNet();
			break;
		case "rechazada":
			toast.error(
				errorMessage({ code: "Rejected", params: { motivo: a.motivo } }, standaloneTranslation),
			);
			void leaveNet();
			break;
	}
}

/** Pone la pantalla al día con lo que tiene Rust (al abrir la pestaña). */
export async function refreshNet() {
	try {
		const e = await call("net_state");
		useNet.getState().poner({
			papel: e.papel,
			codigo: e.codigo,
			// El invitado sabe de la sala por los avisos (Rust no la guarda).
			...(e.papel === "anfitrion" || e.papel === null ? { sala: e.sala } : {}),
			empezada: e.empezada,
		});
		if (e.papel) await startListening();
	} catch {
		/* sin red */
	}
}

/** Abre una partida en red y deja el código a la vista. */
export async function createGame(nickname: string, deck: string | null): Promise<boolean> {
	await startListening();
	try {
		await call("net_create", { nickname: nickname, deck });
		await refreshNet();
		return true;
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** Cambia cómo se llama esta app en la sala de espera (los demás lo ven al momento). */
export async function changeNickname(nickname: string) {
	try {
		await call("net_nickname", { nickname: nickname });
	} catch {
		/* ya no está en la sala */
	}
}

/** El anfitrión cambia el deck con el que se le ve en la sala. */
export async function changeHostDeck(deckId: string): Promise<boolean> {
	try {
		await call("net_host_deck", { deckId });
		return true;
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** Un invitado cambia el deck (y la lista) con el que juega: lo prepara y se lo manda al anfitrión. */
export function changeGuestDeck(
	deckId: string,
	list: string | null,
	format: Format,
): Promise<boolean> {
	return withProgress(
		() => call("net_deck", { deckId, list: list, format: format }),
		async () => true,
	);
}

/** Se une con un código (prepara antes el deck, con su progreso). */
export async function joinGame(request: JoinRequest): Promise<boolean> {
	await startListening();
	const ok = await withProgress(
		() => call("net_join", { request: request }),
		async () => true,
	);
	if (ok) await refreshNet();
	return ok;
}

/**
 * Vuelve a la partida en red de la que se cayó (`red/vuelta.rs`): desde la
 * entrada o con la mesa abierta tras perder la conexión.
 */
export async function rejoinNet(): Promise<boolean> {
	await startListening();
	const ok = await withProgress(
		() => call("net_rejoin"),
		async () => true,
	);
	if (ok) {
		// Con la mesa abierta no llega «empezada»: la conexión vuelve sin más.
		useNet.getState().poner({ conexion: "conectada", intento: 0, candidato: null });
		await refreshNet();
	}
	return ok;
}

/** El anfitrión empieza con los de la sala; `invitados` son sus ids (`EnSala.id`) por asiento. */
export async function startNetGame(config: TableConfig, invited: number[]): Promise<boolean> {
	const ok = await withRoulette(config, () =>
		withProgress(() => call("net_start", { config, guests: invited })),
	);
	if (ok) useNet.getState().poner({ empezada: true });
	return ok;
}

/** Sale de la partida en red (en la sala; en la mesa, con `salir`). */
export async function leaveNet() {
	try {
		await call("net_leave");
	} catch {
		/* ya no estaba */
	}
	useNet.getState().olvidar();
	useLive.getState().limpiar();
}
