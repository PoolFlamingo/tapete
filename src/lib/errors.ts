import type { AppError } from "@/bindings/AppError";
import type { ErrorCode } from "@/bindings/ErrorCode";
import { markForTranslation } from "@/components/language-provider";

/**
 * El texto de cada código de error de Rust (`src-tauri/src/error.rs`), en
 * español; `t()` lo pasa al idioma de la interfaz. Los `{datos}` salen de
 * `params`.
 */
const TEXTS: Record<ErrorCode, string> = {
	Network: markForTranslation("No hay conexión o el servidor no responde."),
	RateLimited: markForTranslation(
		"El servicio pide ir más despacio. Vuelve a intentarlo en un momento.",
	),
	NotFound: markForTranslation("No se ha encontrado lo que se buscaba."),
	Io: markForTranslation("No se ha podido leer o escribir en el disco."),
	Db: markForTranslation("La biblioteca local ha dado un error."),
	InvalidInput: markForTranslation("Los datos no son válidos."),
	Cancelled: markForTranslation("Cancelado."),
	Pdf: markForTranslation("No se ha podido generar el PDF."),
	Image: markForTranslation("No se ha podido procesar la imagen."),
	Unsupported: markForTranslation("Ese formato de fichero no se admite."),
	Busy: markForTranslation("Hay un trabajo en marcha; espera a que termine."),
	Internal: markForTranslation("Error interno inesperado."),
	Rejected: markForTranslation("La mesa no deja hacer eso ahora."),
	Server: markForTranslation("El servidor ha dado un error."),
};

/**
 * Los rechazos de la mesa (`mesa::Rechazo`, en `params.motivo`), la
 * actualización que espera a la partida (`Busy` con `motivo: partida`) y los
 * errores del servidor de Tapete (`params.code`), con su texto propio. Lo que
 * no esté aquí sale con el texto general de su código.
 */
const REASONS: Partial<Record<ErrorCode, Record<string, string>>> = {
	Busy: {
		partida: markForTranslation(
			"Hay una partida abierta: termínala o sal de la mesa para actualizar.",
		),
	},
	InvalidInput: {
		falta_lista: markForTranslation(
			"Este deck tiene más cartas de las que se juegan: elige una lista para jugar.",
		),
		lista: markForTranslation("La lista para jugar no vale para este formato: revísala."),
		lista_sin_nombre: markForTranslation("Ponle un nombre a la lista."),
		codigo: markForTranslation("Ese código no es válido: cópialo entero, empieza por PB1-."),
		// El de pasar un deck (`PBD1-…`) pegado donde va el de una partida.
		codigo_de_deck: markForTranslation(
			"Ese es el código de «Recibir un deck» (empieza por PBD1-), no el de una partida.",
		),
		deck: markForTranslation("Elige un deck para jugar."),
		identidad: markForTranslation("Ese fichero no es una identidad de Tapete."),
		// Amigos y mensajes (`commands/amigos.rs`).
		amigos_apagado: markForTranslation("Primero acepta usar amigos."),
		mensaje_largo: markForTranslation("El mensaje es demasiado largo."),
		vacio: markForTranslation("Escribe algo antes de enviarlo."),
		sin_rele: markForTranslation(
			"Esa partida no se puede compartir a distancia todavía: espera unos segundos y vuelve a probar.",
		),
	},
	// Los de `crate::error::{red, estado_http}`: el porqué de un fallo de red.
	Network: {
		conexion: markForTranslation(
			"No se ha podido conectar con el servidor. Revisa la conexión y que el cortafuegos o el antivirus dejen salir a la app.",
		),
		tiempo: markForTranslation(
			"El servidor ha tardado demasiado en responder. Vuelve a intentarlo.",
		),
		respuesta: markForTranslation("El servidor ha mandado una respuesta que la app no entiende."),
		rechazo: markForTranslation(
			"El servidor ha rechazado la petición (error {estado}). Suele ser una VPN, un proxy o la red bloqueada: prueba con otra conexión.",
		),
		estado: markForTranslation(
			"El servidor ha devuelto un error ({estado}). Vuelve a intentarlo más tarde.",
		),
		sin_respuesta: markForTranslation("El anfitrión no responde."),
		desconectado: markForTranslation("Se ha perdido la conexión con la partida."),
	},
	NotFound: {
		sin_sala: markForTranslation("No hay ninguna partida en red abierta."),
		sin_vuelta: markForTranslation("Ya no hay ninguna partida a la que volver."),
	},
	Rejected: {
		NoExiste: markForTranslation("Esa carta o ese jugador ya no está ahí."),
		SinPermiso: markForTranslation("Eso es de otro jugador: no puedes tocarlo."),
		ZonaVacia: markForTranslation("No queda ninguna carta ahí."),
		FueraDeTurno: markForTranslation("Solo el jugador activo puede hacer eso."),
		Limite: markForTranslation("Es demasiado (un número o un texto pasa del límite)."),
		NoSePuede: markForTranslation("Eso no se puede hacer ahora."),
		codigo: markForTranslation("El código no es el de esta partida: pide uno nuevo al anfitrión."),
		version: markForTranslation("Tenéis versiones distintas de la app: actualizad los dos."),
		llena: markForTranslation("La partida está llena."),
		empezada: markForTranslation("La partida ya ha empezado: puedes entrar a mirar."),
		sin_deck: markForTranslation("La partida empezó sin ti: no habías elegido deck."),
		ritmo: markForTranslation("Demasiadas acciones seguidas: espera un momento."),
		espectador: markForTranslation("Estás mirando: los espectadores no pueden jugar."),
		sin_partida: markForTranslation("La partida aún no ha empezado."),
		expulsado: markForTranslation("El anfitrión te ha expulsado de la partida."),
		no_anfitrion: markForTranslation("Solo el anfitrión puede hacer eso."),
		sin_mayoria: markForTranslation(
			"Sin la mayoría de los jugadores conectados no se juega: espera a que vuelvan.",
		),
		no_activo: markForTranslation("Ese anfitrión aún no tiene la mayoría de los jugadores."),
		partida_abierta: markForTranslation(
			"Hay una partida abierta: sal de la mesa para ver una repetición.",
		),
		sin_registro: markForTranslation("Esta partida no se guardó entera: no se puede repetir."),
		sin_terminar: markForTranslation("La partida aún no ha terminado."),
		sala_cambio: markForTranslation(
			"La sala ha cambiado mientras elegías: revisa los jugadores y vuelve a empezar.",
		),
		ajeno: markForTranslation("En red cada uno cambia solo su propio mazo."),
		sin_mazos: markForTranslation(
			"Tras el traspaso del anfitrión no se puede abrir otra partida del encuentro: ya no están los mazos de todos.",
		),
		cambio: markForTranslation("Ese cambio de banquillo no encaja: revisa las cartas."),
		repeticion: markForTranslation("Estás viendo una repetición: no se puede jugar."),
	},
	Unsupported: {
		version: markForTranslation(
			"Esta partida es de una versión más nueva de la app: actualiza para verla.",
		),
		// Android: se ha abierto su ajuste de «instalar apps desconocidas»
		// (`android::instalar_apk`).
		// «Identificar por foto»: el escáner en vivo (`reconocer::vivo`).
		camara: markForTranslation("Este dispositivo no tiene una cámara que se pueda usar aquí."),
		permiso_camara: markForTranslation(
			"Tapete necesita permiso para usar la cámara. Dáselo en los ajustes de Android.",
		),
		instalar_permiso: markForTranslation(
			"Android necesita tu permiso para instalar la actualización: se ha abierto su ajuste. Permite instalar apps desde Tapete, vuelve y pulsa «Instalar» otra vez.",
		),
	},
	// Los códigos del servidor de Tapete (`params.code`; `docs/api.md` del servidor).
	Server: {
		bad_request: markForTranslation("El servidor no ha entendido la petición."),
		payload_too_large: markForTranslation("El mensaje es demasiado largo."),
		message_too_large: markForTranslation("El mensaje es demasiado largo."),
		missing_signature: markForTranslation("El servidor no ha reconocido esta instalación."),
		bad_key: markForTranslation("El servidor no ha reconocido esta instalación."),
		bad_timestamp: markForTranslation("El servidor no ha reconocido esta instalación."),
		bad_nonce: markForTranslation("El servidor no ha reconocido esta instalación."),
		bad_signature: markForTranslation("El servidor no ha reconocido esta instalación."),
		replayed_nonce: markForTranslation("El servidor no ha reconocido esta instalación."),
		clock_skew: markForTranslation(
			"La hora de este equipo no es correcta: ajústala (o pon la hora automática) y vuelve a probar.",
		),
		not_registered: markForTranslation("Este equipo ya no está dado de alta en el servidor."),
		player_blocked: markForTranslation("El servidor ha bloqueado esta instalación."),
		app_outdated: markForTranslation("Esta versión de la app ya no vale para amigos: actualízala."),
		rate_limited: markForTranslation("Demasiado seguido: espera un momento y vuelve a probar."),
		too_many_connections: markForTranslation(
			"Demasiado seguido: espera un momento y vuelve a probar.",
		),
		bad_encryption_key: markForTranslation(
			"La clave de cifrado de esa persona no está bien firmada: no se le puede escribir.",
		),
		friend_code_not_found: markForTranslation("Ese código de amigo no existe."),
		cannot_befriend_self: markForTranslation("Ese es tu propio código."),
		already_friends: markForTranslation("Ya sois amigos."),
		blocked_by_you: markForTranslation("Tienes bloqueada a esa persona: desbloquéala primero."),
		daily_request_limit: markForTranslation("Has pedido demasiadas amistades hoy: prueba mañana."),
		request_not_found: markForTranslation("Esa solicitud ya no existe."),
		not_friends: markForTranslation("Ya no sois amigos: no se le puede escribir."),
		recipient_inbox_full: markForTranslation(
			"Esa persona tiene demasiados mensajes sin leer: espera a que los lea.",
		),
		daily_report_limit: markForTranslation("Has enviado demasiadas denuncias hoy."),
		internal: markForTranslation("El servidor ha tenido un problema: prueba más tarde."),
		maintenance: markForTranslation("El servidor está en mantenimiento: prueba en unos minutos."),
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
