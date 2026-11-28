import type { AppError } from "@/bindings/AppError";
import type { ErrorCode } from "@/bindings/ErrorCode";
import { markForTranslation } from "@/components/language-provider";

/**
 * El texto de cada código de error de Rust (`src-tauri/src/error.rs`), en
 * español; `t()` lo pasa al idioma de la interfaz. Los `{datos}` salen de
 * `params`.
 */
const TEXTS: Record<ErrorCode, string> = {
	Network: markForTranslation("No connection, or the server isn't responding."),
	RateLimited: markForTranslation("The service is asking us to slow down. Try again in a moment."),
	NotFound: markForTranslation("What you were looking for wasn't found."),
	Io: markForTranslation("Couldn't read from or write to the disk."),
	Db: markForTranslation("The local library returned an error."),
	InvalidInput: markForTranslation("The data isn't valid."),
	Cancelled: markForTranslation("Cancelled."),
	Pdf: markForTranslation("Couldn't create the PDF."),
	Image: markForTranslation("Couldn't process the image."),
	Unsupported: markForTranslation("That file format isn't supported."),
	Busy: markForTranslation("A job is running; wait for it to finish."),
	Internal: markForTranslation("Unexpected internal error."),
	Rejected: markForTranslation("The table doesn't allow that right now."),
	Server: markForTranslation("The server returned an error."),
};

/**
 * Los rechazos de la mesa (`mesa::Rechazo`, en `params.motivo`), la
 * actualización que espera a la partida (`Busy` con `motivo: partida`) y los
 * errores del servidor de Tapete (`params.code`), con su texto propio. Lo que
 * no esté aquí sale con el texto general de su código.
 */
const REASONS: Partial<Record<ErrorCode, Record<string, string>>> = {
	Busy: {
		partida: markForTranslation("A game is open: finish it or leave the table to update."),
	},
	InvalidInput: {
		falta_lista: markForTranslation(
			"This deck has more cards than are played: choose a game list.",
		),
		lista: markForTranslation("The game list isn't valid for this format: review it."),
		lista_sin_nombre: markForTranslation("Give the list a name."),
		codigo: markForTranslation("That code isn't valid: copy all of it, it starts with PB1-."),
		// El de pasar un deck (`PBD1-…`) pegado donde va el de una partida.
		codigo_de_deck: markForTranslation(
			"That is the code from “Receive a deck” (it starts with PBD1-), not a game code.",
		),
		deck: markForTranslation("Choose a deck to play."),
		identidad: markForTranslation("That file is not a Tapete identity."),
		// Amigos y mensajes (`commands/amigos.rs`).
		amigos_apagado: markForTranslation("First agree to use friends."),
		mensaje_largo: markForTranslation("The message is too long."),
		vacio: markForTranslation("Write something before sending it."),
		sin_rele: markForTranslation(
			"That game can't be shared remotely yet: wait a few seconds and try again.",
		),
	},
	// Los de `crate::error::{red, estado_http}`: el porqué de un fallo de red.
	Network: {
		conexion: markForTranslation(
			"Couldn't connect to the server. Check your connection and that your firewall or antivirus lets the app go online.",
		),
		tiempo: markForTranslation("The server took too long to respond. Try again."),
		respuesta: markForTranslation("The server sent a response the app doesn't understand."),
		rechazo: markForTranslation(
			"The server refused the request (error {estado}). This is usually a VPN, a proxy or a blocked network: try another connection.",
		),
		estado: markForTranslation("The server returned an error ({estado}). Try again later."),
		sin_respuesta: markForTranslation("The host isn't responding."),
		desconectado: markForTranslation("The connection to the game has been lost."),
	},
	NotFound: {
		sin_sala: markForTranslation("There's no online game open."),
		sin_vuelta: markForTranslation("There is no longer any game to go back to."),
	},
	Rejected: {
		NoExiste: markForTranslation("That card or player is no longer there."),
		SinPermiso: markForTranslation("That belongs to another player: you can't touch it."),
		ZonaVacia: markForTranslation("There are no cards left there."),
		FueraDeTurno: markForTranslation("Only the active player can do that."),
		Limite: markForTranslation("That's too much (a number or text exceeds the limit)."),
		NoSePuede: markForTranslation("That can't be done right now."),
		codigo: markForTranslation("The code isn't this game's: ask the host for a new one."),
		version: markForTranslation(
			"You have different versions of the app: both of you should update.",
		),
		llena: markForTranslation("The game is full."),
		empezada: markForTranslation("The game has already started: you can join to watch."),
		sin_deck: markForTranslation("The game started without you: you hadn't chosen a deck."),
		ritmo: markForTranslation("Too many actions in a row: wait a moment."),
		espectador: markForTranslation("You're watching: spectators can't play."),
		sin_partida: markForTranslation("The game hasn't started yet."),
		expulsado: markForTranslation("The host has removed you from the game."),
		no_anfitrion: markForTranslation("Only the host can do that."),
		sin_mayoria: markForTranslation(
			"Without most of the players connected nobody can play: wait for them to come back.",
		),
		no_activo: markForTranslation("That host doesn't have most of the players yet."),
		partida_abierta: markForTranslation("A game is open: leave the table to watch a replay."),
		sin_registro: markForTranslation("This game wasn't saved in full: it can't be replayed."),
		sin_terminar: markForTranslation("The game hasn't finished yet."),
		sala_cambio: markForTranslation(
			"The room changed while you were choosing: check the players and start again.",
		),
		ajeno: markForTranslation("Online, everyone changes only their own deck."),
		sin_mazos: markForTranslation(
			"After a host handover the next game of the match can't be opened: everyone's decks are no longer there.",
		),
		cambio: markForTranslation("That sideboard swap doesn't fit: check the cards."),
		repeticion: markForTranslation("You're watching a replay: you can't play."),
	},
	Unsupported: {
		version: markForTranslation(
			"This game is from a newer version of the app: update to watch it.",
		),
		// Android: se ha abierto su ajuste de «instalar apps desconocidas»
		// (`android::instalar_apk`).
		// «Identificar por foto»: el escáner en vivo (`reconocer::vivo`).
		camara: markForTranslation("This device has no camera that can be used here."),
		permiso_camara: markForTranslation(
			"Tapete needs permission to use the camera. Grant it in Android settings.",
		),
		instalar_permiso: markForTranslation(
			"Android needs your permission to install the update: its setting has been opened. Allow installing apps from Tapete, come back and tap “Install” again.",
		),
	},
	// Los códigos del servidor de Tapete (`params.code`; `docs/api.md` del servidor).
	Server: {
		bad_request: markForTranslation("The server didn't understand the request."),
		payload_too_large: markForTranslation("The message is too long."),
		message_too_large: markForTranslation("The message is too long."),
		missing_signature: markForTranslation("The server didn't recognise this installation."),
		bad_key: markForTranslation("The server didn't recognise this installation."),
		bad_timestamp: markForTranslation("The server didn't recognise this installation."),
		bad_nonce: markForTranslation("The server didn't recognise this installation."),
		bad_signature: markForTranslation("The server didn't recognise this installation."),
		replayed_nonce: markForTranslation("The server didn't recognise this installation."),
		clock_skew: markForTranslation(
			"This device's clock is wrong: set it (or turn on automatic time) and try again.",
		),
		not_registered: markForTranslation("This device is no longer registered on the server."),
		player_blocked: markForTranslation("The server has blocked this installation."),
		app_outdated: markForTranslation(
			"This version of the app no longer works with friends: update it.",
		),
		rate_limited: markForTranslation("Too many in a row: wait a moment and try again."),
		too_many_connections: markForTranslation("Too many in a row: wait a moment and try again."),
		bad_encryption_key: markForTranslation(
			"That person's encryption key isn't properly signed: you can't message them.",
		),
		friend_code_not_found: markForTranslation("That friend code doesn't exist."),
		cannot_befriend_self: markForTranslation("That's your own code."),
		already_friends: markForTranslation("You're already friends."),
		blocked_by_you: markForTranslation("You've blocked that person: unblock them first."),
		daily_request_limit: markForTranslation(
			"You've sent too many friend requests today: try tomorrow.",
		),
		request_not_found: markForTranslation("That request no longer exists."),
		not_friends: markForTranslation("You're no longer friends: you can't message them."),
		recipient_inbox_full: markForTranslation(
			"That person has too many unread messages: wait until they read them.",
		),
		daily_report_limit: markForTranslation("You've sent too many reports today."),
		internal: markForTranslation("The server ran into a problem: try again later."),
		maintenance: markForTranslation("The server is under maintenance: try again in a few minutes."),
	},
};

/** ¿Es un `AppError` de Rust? (Lo que llega del `invoke` es `unknown`.) */
export function isAppError(e: unknown): e is AppError {
	if (typeof e !== "object" || e === null) return false;
	const code = (e as { code?: unknown }).code;
	return typeof code === "string" && code in TEXTS;
}

/** Cualquier error, en una frase para la persona. */
export function errorMessage(
	e: unknown,
	t: (es: string, vars?: Record<string, string | number>) => string,
): string {
	if (isAppError(e)) {
		const key = e.params.motivo ?? e.params.code;
		const own = key ? REASONS[e.code]?.[key] : undefined;
		return t(own ?? TEXTS[e.code], e.params);
	}
	if (e instanceof Error) return e.message;
	return String(e);
}
