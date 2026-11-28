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
 * **The online game from the screen** (direct code, Phase E): create one and
 * give the code, join with one, start and leave. Rust reports through
 * `red://aviso` about the room, that it is starting and the connection; here it
 * is listened to from first use until the app closes.
 */
let listening: Promise<UnlistenFn> | null = null;

export function startListening(): Promise<UnlistenFn> {
	listening ??= listen<NetNotice>("red://aviso", (e) => onNetNotice(e.payload));
	return listening;
}

/** How long "coming back" lasts after returning from the background, in ms. */
export const REJOIN_MS = 20_000;

/**
 * On returning from the background (Android freezes the app and cuts its
 * connections), the online game reconnects by itself. Until it does, the screen
 * reports it as "reconnecting" and not as a lost connection, and catches up with
 * what Rust has. It is listened to once, from when the tab is opened.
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
							markForTranslation("You are now the host: the game goes on with your copy."),
						)
					: standaloneTranslation(markForTranslation("{nombre} is the new host."), {
							nombre: useTable.getState().jugadores[a.jugador]?.nombre ?? "?",
						}),
			);
			// The role (and the code, if it is now the host) change.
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
				// Where each one is now: if it already moved, its previous place is not hidden.
				const table = useTable.getState().cartas;
				const origins: Record<number, Origin> = {};
				for (const id of cards) {
					const c = table[id];
					if (c) origins[id] = originOf(c);
				}
				// They were already seen going to their place: when the move arrives they are not animated again.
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
			toast(standaloneTranslation(markForTranslation("The host has closed the game.")));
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

/** Updates the screen with what Rust has (on opening the tab). */
export async function refreshNet() {
	try {
		const e = await call("net_state");
		useNet.getState().poner({
			papel: e.papel,
			codigo: e.codigo,
			// The guest learns about the room from the notices (Rust does not keep it).
			...(e.papel === "anfitrion" || e.papel === null ? { sala: e.sala } : {}),
			empezada: e.empezada,
		});
		if (e.papel) await startListening();
	} catch {
		/* no network */
	}
}

/** Opens an online game and leaves the code in view. */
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

/** Changes what this app is called in the waiting room (the others see it right away). */
export async function changeNickname(nickname: string) {
	try {
		await call("net_nickname", { nickname: nickname });
	} catch {
		/* no longer in the room */
	}
}

/** The host changes the deck they are seen with in the room. */
export async function changeHostDeck(deckId: string): Promise<boolean> {
	try {
		await call("net_host_deck", { deckId });
		return true;
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** A guest changes the deck (and list) they play with: prepares it and sends it to the host. */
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

/** Joins with a code (preparing the deck first, with its progress). */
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
 * Returns to the online game it dropped from (`net/rejoin.rs`): from the entry
 * or with the table open after losing the connection.
 */
export async function rejoinNet(): Promise<boolean> {
	await startListening();
	const ok = await withProgress(
		() => call("net_rejoin"),
		async () => true,
	);
	if (ok) {
		// With the table open "started" does not arrive: the connection just comes back.
		useNet.getState().poner({ conexion: "conectada", intento: 0, candidato: null });
		await refreshNet();
	}
	return ok;
}

/** The host starts with those in the room; `invited` are their ids (`RoomMember.id`) by seat. */
export async function startNetGame(config: TableConfig, invited: number[]): Promise<boolean> {
	const ok = await withRoulette(config, () =>
		withProgress(() => call("net_start", { config, guests: invited })),
	);
	if (ok) useNet.getState().poner({ empezada: true });
	return ok;
}

/** Leaves the online game (in the room; at the table, with `leave`). */
export async function leaveNet() {
	try {
		await call("net_leave");
	} catch {
		/* already gone */
	}
	useNet.getState().olvidar();
	useLive.getState().limpiar();
}
