import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { Destination } from "@/bindings/Destination";
import type { Event } from "@/bindings/Event";
import { markForTranslation } from "@/components/language-provider";
import type { Table } from "@/stores/table-store";
import { logName } from "./counters";
import { logLine } from "./sparring/texts";

type T = (source: string, vars?: Record<string, string | number>) => string;

/**
 * **El registro en palabras**: cada evento llega como dato (`Cambio`) y aquí
 * se escribe con `t()` en el idioma de la interfaz. Rust nunca escribe
 * prosa. Lo oculto se escribe según quien mira: «roba 2 cartas», nunca
 * cuáles; una carta que no se ve es «una carta».
 */

/** Las acciones y su frase (con `{quien}` y lo demás). */
export const PHRASES: Record<Action["que"], string> = {
	mover: markForTranslation("{quien} moves {cartas} {destino}"),
	girar: markForTranslation("{quien} taps or untaps {cartas}"),
	bocaAbajo: markForTranslation("{quien} turns {cartas} face down"),
	cambiarCara: markForTranslation("{quien} transforms {carta}"),
	contador: markForTranslation("{quien} changes the {tipo} counters on {cartas} ({delta})"),
	fijarContador: markForTranslation("{quien} sets {carta} to {valor} {tipo} counters"),
	multiplicarContadores: markForTranslation("{quien} multiplies the counters on {carta}"),
	contadorClave: markForTranslation("{quien} changes {palabra} on {cartas}"),
	pt: markForTranslation("{quien} changes the power and toughness of {carta}"),
	masXMasY: markForTranslation("{quien} gives {x}/{y} to {cartas}"),
	etiqueta: markForTranslation("{quien} changes the labels on {carta}"),
	ponerBolita: markForTranslation("{quien} places a marker"),
	moverBolita: markForTranslation("{quien} moves a marker"),
	quitarBolita: markForTranslation("{quien} removes a marker"),
	ponerNota: markForTranslation("{quien} adds a note: “{texto}”"),
	editarNota: markForTranslation("{quien} changes a note: “{texto}”"),
	quitarNota: markForTranslation("{quien} deletes a note"),
	colocar: markForTranslation("{quien} repositions {cartas}"),
	notaEnCarta: markForTranslation("{quien} writes a note on {carta}: “{texto}”"),
	atarNota: markForTranslation("{quien} pins a note to {carta}"),
	cambiarTapete: markForTranslation("{quien} changes their playmat"),
	adjuntar: markForTranslation("{quien} attaches {carta}"),
	faseFuera: markForTranslation("{quien} phases {cartas} in or out"),
	noEndereza: markForTranslation("{quien} changes whether {cartas} untaps"),
	resaltar: markForTranslation("{quien} highlights {cartas}"),
	copiaFicha: markForTranslation("{quien} creates a copy of {cartas}"),
	darControl: markForTranslation("{quien} gives control of {cartas} to {a}"),
	tomarControl: markForTranslation("{quien} takes control of {cartas}"),
	porJugador: markForTranslation("{texto} ({quien} lo hace)"),
	mirarMano: markForTranslation("{quien} looks at {a}'s hand"),
	habilidadEnPila: markForTranslation("{quien} puts an ability of {carta} on the stack"),
	flecha: markForTranslation("{quien} points to a target"),
	quitarFlechas: markForTranslation("{quien} removes their arrows"),
	quitarFlecha: markForTranslation("{quien} removes an arrow"),
	robar: markForTranslation("{quien} draws {n} cards"),
	moler: markForTranslation("{quien} mills {n} cards"),
	manifestar: markForTranslation("{quien} manifests {n} cards"),
	exiliarDeArriba: markForTranslation("{quien} exiles {n} cards from their library"),
	mirar: markForTranslation("{quien} looks at {n} cards from a library"),
	ordenar: markForTranslation("{quien} puts back the cards they were looking at"),
	revelarArriba: markForTranslation("{quien} reveals {n} cards from their library"),
	ocultarArriba: markForTranslation("{quien} stops revealing the top card"),
	excavar: markForTranslation("{quien} reveals cards from their library"),
	resolverExcavacion: markForTranslation("{quien} decides what to do with the revealed cards"),
	buscar: markForTranslation("{quien} is searching their library"),
	dejarDeMirar: markForTranslation("{quien} stops looking at their library"),
	deArribaRevelada: markForTranslation("{quien} toggles playing with the top card revealed"),
	barajar: markForTranslation("{quien} shuffles their library"),
	rueda: markForTranslation("{quien} does a wheel"),
	enderezarTodo: markForTranslation("{quien} untaps everything"),
	organizar: markForTranslation("{quien} arranges their battlefield"),
	crearFicha: markForTranslation("{quien} creates {n} tokens"),
	mulligan: markForTranslation("{quien} mulligans"),
	quedarseCon: markForTranslation("{quien} keeps their hand"),
	vida: markForTranslation("{a}: {delta} life"),
	vidaATodos: markForTranslation("{quien}: {delta} life to everyone"),
	drenar: markForTranslation("{quien} drains {n}"),
	extorsion: markForTranslation("{quien} extorts {n}"),
	veneno: markForTranslation("{a}: {delta} poison"),
	danoComandante: markForTranslation("{a} takes {delta} commander damage"),
	contadorJugador: markForTranslation("{a}: {delta} {tipo}"),
	designar: markForTranslation("{quien} changes a designation"),
	diaNoche: markForTranslation("{quien} changes day and night"),
	lanzamientos: markForTranslation("{quien} changes how many times {carta} has been cast"),
	sinCosteExtra: markForTranslation("{quien} changes the tax of {carta}"),
	revelarMano: markForTranslation("{quien} toggles revealing their hand"),
	revelarA: markForTranslation("{quien} shows {cartas}"),
	mostrarATodos: markForTranslation("{quien} shows {cartas} to everyone"),
	dejarDeMostrar: markForTranslation("{quien} stops showing {cartas}"),
	jugarBocaAbajo: markForTranslation("{quien} plays a card face down"),
	descartar: markForTranslation("{quien} discards"),
	eliminar: markForTranslation("{a} is out of the game"),
	conceder: markForTranslation("{quien} concedes"),
	vidaFantasma: markForTranslation("Ghost: {delta} life"),
	danoComandanteFantasma: markForTranslation("The ghost takes {delta} commander damage"),
	venenoFantasma: markForTranslation("Ghost: {delta} poison"),
	verFantasma: markForTranslation("{quien} toggles the ghost's visibility"),
	anadirFantasma: markForTranslation("{quien} adds a ghost"),
	quitarFantasma: markForTranslation("{quien} removes ghost {i}"),
	vidaOtroFantasma: markForTranslation("Ghost {i}: {delta} life"),
	danoComandanteOtroFantasma: markForTranslation("Ghost {i} takes {delta} commander damage"),
	venenoOtroFantasma: markForTranslation("Ghost {i}: {delta} poison"),
	senal: markForTranslation("{quien} changes their signal"),
	pasarTurno: markForTranslation("{quien} passes the turn"),
	turnoExtra: markForTranslation("{a} will take an extra turn"),
	pausar: markForTranslation("{quien} pauses or resumes the game"),
	saltarTurno: markForTranslation("{quien} skips {a}'s turn"),
	reiniciar: markForTranslation("{quien} starts another game"),
	tirarDados: markForTranslation("{quien} rolls dice"),
	moneda: markForTranslation("{quien} flips a coin"),
	dadoPlanar: markForTranslation("{quien} rolls the planar die"),
	planeswalk: markForTranslation("{quien} planeswalks"),
	ponerEnMarcha: markForTranslation("{quien} sets a scheme in motion"),
	abandonarPlan: markForTranslation("{quien} abandons {carta}"),
	resolver: markForTranslation("{quien} resolves {carta}"),
	apilarDespues: markForTranslation("{quien} puts {carta} on the stack"),
	amontonar: markForTranslation("{quien} piles up {cartas}"),
	sacarDelMonton: markForTranslation("{quien} takes {n} from the pile"),
	cambiarMonton: markForTranslation("{quien} changes a pile ({delta})"),
	separar: markForTranslation("{quien} splits a pile"),
	agrupar: markForTranslation("{quien} groups {cartas}"),
	alAzarDe: markForTranslation("{quien} takes a card at random"),
	todoAlFondoAlAzar: markForTranslation("{quien} puts a whole zone on the bottom of their library"),
	barajarTodoDentro: markForTranslation("{quien} shuffles a whole zone into their library"),
	exiliarTodo: markForTranslation("{quien} exiles a whole zone"),
	intensidadSparring: markForTranslation("{quien} changes the sparring intensity"),
	decidirSparring: markForTranslation("{quien} responds to the ghost"),
	chat: markForTranslation("{quien}: {texto}"),
	aviso: markForTranslation("{quien} sends an alert"),
	terminar: markForTranslation("{quien} ends the game"),
	deshacer: markForTranslation("{quien} undoes"),
	rehacer: markForTranslation("{quien} redoes"),
};

/** Las que cuentan cartas, con una sola (la fuente española no tiene plural). */
const SINGULAR_PHRASES: Partial<Record<Action["que"], string>> = {
	robar: markForTranslation("{quien} draws a card"),
	moler: markForTranslation("{quien} mills a card"),
	manifestar: markForTranslation("{quien} manifests a card"),
	exiliarDeArriba: markForTranslation("{quien} exiles the top card of their library"),
	mirar: markForTranslation("{quien} looks at a card from a library"),
	revelarArriba: markForTranslation("{quien} reveals the top card of their library"),
	crearFicha: markForTranslation("{quien} creates a token"),
};

const DESTINATIONS: Record<string, string> = {
	biblioteca: markForTranslation("to the library"),
	mano: markForTranslation("to the hand"),
	campo: markForTranslation("onto the battlefield"),
	cementerio: markForTranslation("to the graveyard"),
	exilio: markForTranslation("into exile"),
	mando: markForTranslation("to the command zone"),
	banquillo: markForTranslation("to the sideboard"),
	planes: markForTranslation("to the schemes"),
	planesEnMarcha: markForTranslation("to the ongoing schemes"),
	pila: markForTranslation("onto the stack"),
	planos: markForTranslation("to the planes"),
	planoActivo: markForTranslation("to the active plane"),
};

/** Marcas que envuelven el nombre de una carta cuando se pide el texto en piezas. */
const OPEN_MARK = "\u0001";
const MIDDLE_MARK = "\u0002";
const CLOSE_MARK = "\u0003";
/** Las de una carta del fantasma, que no está en la mesa y se señala por su nombre. */
const OPEN_GHOST_MARK = "\u0004";
const CLOSE_GHOST_MARK = "\u0005";

function cardName(m: Pick<Table, "cartas">, id: CardId, t: T, markup: boolean): string {
	const name = m.cartas[id]?.origen?.nombre;
	if (!name) return t("a card");
	return markup ? `${OPEN_MARK}${id}${MIDDLE_MARK}${name}${CLOSE_MARK}` : name;
}

function cardNames(m: Pick<Table, "cartas">, ids: CardId[], t: T, markup: boolean): string {
	if (ids.length > 3) return t("{n} cards", { n: ids.length });
	return ids.map((id) => cardName(m, id, t, markup)).join(", ");
}

/** Una pieza de una frase del registro: texto suelto o el nombre de una carta que se puede ver. */
export type TextPart = string | { carta: CardId; nombre: string } | { fantasma: string };

/** Parte un texto escrito con `marcar` en sus piezas (los nombres de carta, aparte). */
export function textParts(text: string): TextPart[] {
	const pieces: TextPart[] = [];
	let rest = text;
	for (;;) {
		const a = rest.indexOf(OPEN_MARK);
		const f = rest.indexOf(OPEN_GHOST_MARK);
		if (f >= 0 && (a < 0 || f < a)) {
			const z = rest.indexOf(CLOSE_GHOST_MARK, f);
			if (z < 0) break;
			if (f > 0) pieces.push(rest.slice(0, f));
			pieces.push({ fantasma: rest.slice(f + 1, z) });
			rest = rest.slice(z + 1);
			continue;
		}
		const z = a < 0 ? -1 : rest.indexOf(CLOSE_MARK, a);
		if (a < 0 || z < 0) break;
		const midpoint = rest.indexOf(MIDDLE_MARK, a);
		if (midpoint < 0 || midpoint > z) break;
		if (a > 0) pieces.push(rest.slice(0, a));
		pieces.push({
			carta: Number(rest.slice(a + 1, midpoint)),
			nombre: rest.slice(midpoint + 1, z),
		});
		rest = rest.slice(z + 1);
	}
	if (rest) pieces.push(rest);
	return pieces;
}

function destination(d: Destination, t: T): string {
	return t(DESTINATIONS[d.zona.zona] ?? "");
}

/** La frase de un evento (vista de quien mira ahora). */
export function eventText(
	ev: Event,
	m: Pick<Table, "cartas" | "jugadores">,
	t: T,
	markup = false,
	time?: string,
): string {
	const who =
		ev.actor.tipo === "jugador" ? (m.jugadores[ev.actor.id]?.nombre ?? "?") : t("The table");
	const c = ev.cambio;
	switch (c.tipo) {
		case "dados":
			return t("{quien} rolls: {tiradas}", {
				quien: who,
				tiradas: c.tiradas.map((x) => `d${x.caras}=${x.valor}`).join(", "),
			});
		case "monedas":
			return t("{quien} flips coins: {resultado}", {
				quien: who,
				resultado: c.lanzamientos
					.map((l) => l.map((x) => (x ? t("heads") : t("tails"))).join("/"))
					.join(", "),
			});
		case "dadoPlanar":
			return t("{quien} rolls the planar die: {cara}", {
				quien: who,
				cara:
					c.cara === "planeswalk" ? t("Planeswalk") : c.cara === "caos" ? t("Chaos") : t("Blank"),
			});
		case "restaurar":
			return c.deshecho === null
				? t("{quien} starts another game", { quien: who })
				: t("{quien} undoes", { quien: who });
		case "sparring": {
			const r = c.reaccion;
			return logLine(
				r,
				r.objetivo.length > 0 ? cardNames(m, r.objetivo, t, markup) : "",
				t,
				markup ? `${OPEN_GHOST_MARK}${r.carta.nombre}${CLOSE_GHOST_MARK}` : r.carta.nombre,
			);
		}
		case "accion":
			break;
	}
	const a = c.accion;
	if (a.que === "porJugador") {
		// «Bob roba 2 cartas (lo hace Ana)».
		const inner: Event = {
			...ev,
			actor: { tipo: "jugador", id: a.jugador },
			cambio: { ...c, accion: a.accion },
		};
		return t(PHRASES.porJugador, { texto: eventText(inner, m, t, markup), quien: who });
	}
	if (a.que === "mirarMano") {
		const from = m.jugadores[a.de]?.nombre ?? "?";
		return a.si
			? t(PHRASES.mirarMano, { quien: who, a: from })
			: t("{quien} stops looking at {a}'s hand", { quien: who, a: from });
	}
	if (a.que === "decidirSparring") {
		return a.decision === "aceptar"
			? t("{quien} resolves the ghost's reaction", { quien: who })
			: a.decision === "teniaRespuesta"
				? t("{quien} had an answer for the ghost", { quien: who })
				: t("{quien} says the ghost's reaction doesn't apply", { quien: who });
	}
	const vars: Record<string, string | number> = { quien: who };
	if (a.que === "colocar")
		vars.cartas = cardNames(
			m,
			a.cartas.map(([c]) => c),
			t,
			markup,
		);
	else if ("cartas" in a && Array.isArray(a.cartas))
		vars.cartas = cardNames(m, a.cartas, t, markup);
	if ("carta" in a && typeof a.carta === "number") vars.carta = cardName(m, a.carta, t, markup);
	if ("n" in a && typeof a.n === "number") vars.n = a.n;
	if (
		(a.que === "ponerNota" || a.que === "editarNota" || a.que === "notaEnCarta") &&
		typeof a.texto === "string"
	) {
		vars.texto = a.texto;
	}
	if (a.que === "notaEnCarta" && a.carta === null) return t(PHRASES.ponerNota, vars);
	if (a.que === "atarNota" && a.carta === null) return t("{quien} unpins a note", vars);
	if (a.que === "quitarFlecha" && a.de.tipo === "carta")
		return t("{quien} removes the arrow from {de}", {
			quien: who,
			de: cardName(m, a.de.id, t, markup),
		});
	if (a.que === "flecha" && a.de.tipo === "carta") {
		const from = cardName(m, a.de.id, t, markup);
		const isAttack = a.tipo === "ataque";
		if (a.a.tipo === "fantasma" || a.a.tipo === "otroFantasma")
			return isAttack
				? t("{quien} attacks the ghost with {de}", { quien: who, de: from })
				: t("{quien} targets the ghost with {de}", { quien: who, de: from });
		if (a.a.tipo === "jugador") {
			const toWhom = m.jugadores[a.a.id]?.nombre ?? "?";
			return isAttack
				? t("{quien} attacks {a} with {de}", { quien: who, a: toWhom, de: from })
				: t("{quien} targets {a} with {de}", { quien: who, a: toWhom, de: from });
		}
		const target = cardName(m, a.a.id, t, markup);
		return isAttack
			? t("{quien} attacks {objetivo} with {de}", { quien: who, objetivo: target, de: from })
			: t("{quien} targets {objetivo} with {de}", { quien: who, objetivo: target, de: from });
	}
	// El primer fantasma es el 1; `fantasma` cuenta desde el segundo.
	if ("fantasma" in a && typeof a.fantasma === "number") vars.i = a.fantasma + 2;
	if ("delta" in a && typeof a.delta === "number")
		vars.delta = a.delta > 0 ? `+${a.delta}` : a.delta;
	if ("jugador" in a && typeof a.jugador === "number")
		vars.a = m.jugadores[a.jugador]?.nombre ?? "?";
	if ("tipo" in a && typeof a.tipo === "string") vars.tipo = logName(a.tipo, t);
	if (a.que === "mover") vars.destino = destination(a.a, t);
	if (a.que === "fijarContador") vars.valor = a.valor;
	if (a.que === "contadorClave") vars.palabra = logName(a.palabra, t);
	if (a.que === "masXMasY") {
		vars.x = a.x;
		vars.y = a.y;
	}
	if (a.que === "crearFicha") vars.n = a.cantidad;
	if (a.que === "chat") vars.texto = a.texto;
	if (a.que === "darControl") vars.a = m.jugadores[a.a]?.nombre ?? "?";
	if (a.que === "tomarControl" && a.hastaFinDeTurno) {
		return t("{quien} takes control of {cartas} until end of turn", vars);
	}
	if (a.que === "eliminar") vars.a = m.jugadores[a.jugador]?.nombre ?? "?";
	if (a.que === "pasarTurno" && time) {
		return t("{quien} passes the turn after {tiempo}", { quien: who, tiempo: time });
	}
	const singular = vars.n === 1 ? SINGULAR_PHRASES[a.que] : undefined;
	return t(singular ?? PHRASES[a.que], vars);
}
