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
	mover: markForTranslation("{quien} mueve {cartas} {destino}"),
	girar: markForTranslation("{quien} gira {cartas}"),
	bocaAbajo: markForTranslation("{quien} pone boca abajo {cartas}"),
	cambiarCara: markForTranslation("{quien} transforma {carta}"),
	contador: markForTranslation("{quien} cambia los contadores {tipo} de {cartas} ({delta})"),
	fijarContador: markForTranslation("{quien} deja {carta} con {valor} contadores {tipo}"),
	multiplicarContadores: markForTranslation("{quien} multiplica los contadores de {carta}"),
	contadorClave: markForTranslation("{quien} cambia {palabra} en {cartas}"),
	pt: markForTranslation("{quien} cambia la fuerza y resistencia de {carta}"),
	masXMasY: markForTranslation("{quien} da {x}/{y} a {cartas}"),
	etiqueta: markForTranslation("{quien} cambia las etiquetas de {carta}"),
	ponerBolita: markForTranslation("{quien} pone una bolita"),
	moverBolita: markForTranslation("{quien} mueve una bolita"),
	quitarBolita: markForTranslation("{quien} quita una bolita"),
	ponerNota: markForTranslation("{quien} apunta una nota: «{texto}»"),
	editarNota: markForTranslation("{quien} cambia una nota: «{texto}»"),
	quitarNota: markForTranslation("{quien} borra una nota"),
	colocar: markForTranslation("{quien} recoloca {cartas}"),
	notaEnCarta: markForTranslation("{quien} apunta una nota en {carta}: «{texto}»"),
	atarNota: markForTranslation("{quien} ata una nota a {carta}"),
	cambiarTapete: markForTranslation("{quien} cambia su tapete"),
	adjuntar: markForTranslation("{quien} adjunta {carta}"),
	faseFuera: markForTranslation("{quien} cambia la fase de {cartas}"),
	noEndereza: markForTranslation("{quien} cambia si {cartas} se endereza"),
	resaltar: markForTranslation("{quien} resalta {cartas}"),
	copiaFicha: markForTranslation("{quien} crea una copia de {cartas}"),
	darControl: markForTranslation("{quien} da el control de {cartas} a {a}"),
	tomarControl: markForTranslation("{quien} toma el control de {cartas}"),
	porJugador: markForTranslation("{texto} (lo hace {quien})"),
	mirarMano: markForTranslation("{quien} mira la mano de {a}"),
	habilidadEnPila: markForTranslation("{quien} pone una habilidad de {carta} en la pila"),
	flecha: markForTranslation("{quien} señala un objetivo"),
	quitarFlechas: markForTranslation("{quien} quita sus flechas"),
	quitarFlecha: markForTranslation("{quien} quita una flecha"),
	robar: markForTranslation("{quien} roba {n} cartas"),
	moler: markForTranslation("{quien} muele {n} cartas"),
	manifestar: markForTranslation("{quien} manifiesta {n} cartas"),
	exiliarDeArriba: markForTranslation("{quien} exilia {n} cartas de su biblioteca"),
	mirar: markForTranslation("{quien} mira {n} cartas de una biblioteca"),
	ordenar: markForTranslation("{quien} coloca las cartas que miraba"),
	revelarArriba: markForTranslation("{quien} revela {n} cartas de su biblioteca"),
	ocultarArriba: markForTranslation("{quien} deja de revelar la carta de arriba"),
	excavar: markForTranslation("{quien} revela cartas de su biblioteca"),
	resolverExcavacion: markForTranslation("{quien} decide qué hace con lo revelado"),
	buscar: markForTranslation("{quien} está buscando en su biblioteca"),
	dejarDeMirar: markForTranslation("{quien} deja de mirar su biblioteca"),
	deArribaRevelada: markForTranslation("{quien} cambia si juega con la de arriba revelada"),
	barajar: markForTranslation("{quien} baraja su biblioteca"),
	rueda: markForTranslation("{quien} hace una rueda"),
	enderezarTodo: markForTranslation("{quien} endereza todo"),
	organizar: markForTranslation("{quien} organiza su campo"),
	crearFicha: markForTranslation("{quien} crea {n} fichas"),
	mulligan: markForTranslation("{quien} hace mulligan"),
	quedarseCon: markForTranslation("{quien} se queda su mano"),
	vida: markForTranslation("{a}: {delta} vidas"),
	vidaATodos: markForTranslation("{quien}: {delta} vidas a todos"),
	drenar: markForTranslation("{quien} drena {n}"),
	extorsion: markForTranslation("{quien} extorsiona {n}"),
	veneno: markForTranslation("{a}: {delta} venenos"),
	danoComandante: markForTranslation("{a} recibe {delta} de daño de comandante"),
	contadorJugador: markForTranslation("{a}: {delta} {tipo}"),
	designar: markForTranslation("{quien} cambia una designación"),
	diaNoche: markForTranslation("{quien} cambia el día y la noche"),
	lanzamientos: markForTranslation("{quien} cambia las veces lanzado de {carta}"),
	sinCosteExtra: markForTranslation("{quien} cambia el impuesto de {carta}"),
	revelarMano: markForTranslation("{quien} cambia si su mano está revelada"),
	revelarA: markForTranslation("{quien} enseña {cartas}"),
	mostrarATodos: markForTranslation("{quien} muestra {cartas} a todos"),
	dejarDeMostrar: markForTranslation("{quien} deja de mostrar {cartas}"),
	jugarBocaAbajo: markForTranslation("{quien} juega una carta boca abajo"),
	descartar: markForTranslation("{quien} descarta"),
	eliminar: markForTranslation("{a} queda fuera de la partida"),
	conceder: markForTranslation("{quien} concede"),
	vidaFantasma: markForTranslation("Fantasma: {delta} vidas"),
	danoComandanteFantasma: markForTranslation("El fantasma recibe {delta} de daño de comandante"),
	venenoFantasma: markForTranslation("Fantasma: {delta} venenos"),
	verFantasma: markForTranslation("{quien} cambia si se ve el fantasma"),
	anadirFantasma: markForTranslation("{quien} añade un fantasma"),
	quitarFantasma: markForTranslation("{quien} quita el fantasma {i}"),
	vidaOtroFantasma: markForTranslation("Fantasma {i}: {delta} vidas"),
	danoComandanteOtroFantasma: markForTranslation(
		"El fantasma {i} recibe {delta} de daño de comandante",
	),
	venenoOtroFantasma: markForTranslation("Fantasma {i}: {delta} venenos"),
	senal: markForTranslation("{quien} cambia su señal"),
	pasarTurno: markForTranslation("{quien} pasa el turno"),
	turnoExtra: markForTranslation("{a} tendrá un turno extra"),
	pausar: markForTranslation("{quien} pausa o reanuda la partida"),
	saltarTurno: markForTranslation("{quien} salta el turno de {a}"),
	reiniciar: markForTranslation("{quien} empieza otra partida"),
	tirarDados: markForTranslation("{quien} tira dados"),
	moneda: markForTranslation("{quien} lanza una moneda"),
	dadoPlanar: markForTranslation("{quien} tira el dado planar"),
	planeswalk: markForTranslation("{quien} hace planeswalk"),
	ponerEnMarcha: markForTranslation("{quien} pone en marcha un plan"),
	abandonarPlan: markForTranslation("{quien} abandona {carta}"),
	resolver: markForTranslation("{quien} resuelve {carta}"),
	apilarDespues: markForTranslation("{quien} pone {carta} en la pila"),
	amontonar: markForTranslation("{quien} amontona {cartas}"),
	sacarDelMonton: markForTranslation("{quien} saca {n} del montón"),
	cambiarMonton: markForTranslation("{quien} cambia un montón ({delta})"),
	separar: markForTranslation("{quien} separa un montón"),
	agrupar: markForTranslation("{quien} agrupa {cartas}"),
	alAzarDe: markForTranslation("{quien} saca una carta al azar"),
	todoAlFondoAlAzar: markForTranslation("{quien} pone una zona entera al fondo de su biblioteca"),
	barajarTodoDentro: markForTranslation("{quien} baraja una zona entera en su biblioteca"),
	exiliarTodo: markForTranslation("{quien} exilia una zona entera"),
	intensidadSparring: markForTranslation("{quien} cambia la intensidad del sparring"),
	decidirSparring: markForTranslation("{quien} responde al fantasma"),
	chat: markForTranslation("{quien}: {texto}"),
	aviso: markForTranslation("{quien} avisa"),
	terminar: markForTranslation("{quien} termina la partida"),
	deshacer: markForTranslation("{quien} deshace"),
	rehacer: markForTranslation("{quien} rehace"),
};

/** Las que cuentan cartas, con una sola (la fuente española no tiene plural). */
const SINGULAR_PHRASES: Partial<Record<Action["que"], string>> = {
	robar: markForTranslation("{quien} roba una carta"),
	moler: markForTranslation("{quien} muele una carta"),
	manifestar: markForTranslation("{quien} manifiesta una carta"),
	exiliarDeArriba: markForTranslation("{quien} exilia la carta de arriba de su biblioteca"),
	mirar: markForTranslation("{quien} mira una carta de una biblioteca"),
	revelarArriba: markForTranslation("{quien} revela la carta de arriba de su biblioteca"),
	crearFicha: markForTranslation("{quien} crea una ficha"),
};

const DESTINATIONS: Record<string, string> = {
	biblioteca: markForTranslation("a la biblioteca"),
	mano: markForTranslation("a la mano"),
	campo: markForTranslation("al campo"),
	cementerio: markForTranslation("al cementerio"),
	exilio: markForTranslation("al exilio"),
	mando: markForTranslation("al mando"),
	banquillo: markForTranslation("al banquillo"),
	planes: markForTranslation("a los planes"),
	planesEnMarcha: markForTranslation("a los planes en marcha"),
	pila: markForTranslation("a la pila"),
	planos: markForTranslation("a los planos"),
	planoActivo: markForTranslation("al plano activo"),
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
	if (!name) return t("una carta");
	return markup ? `${OPEN_MARK}${id}${MIDDLE_MARK}${name}${CLOSE_MARK}` : name;
}

function cardNames(m: Pick<Table, "cartas">, ids: CardId[], t: T, markup: boolean): string {
	if (ids.length > 3) return t("{n} cartas", { n: ids.length });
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
		ev.actor.tipo === "jugador" ? (m.jugadores[ev.actor.id]?.nombre ?? "?") : t("La mesa");
	const c = ev.cambio;
	switch (c.tipo) {
		case "dados":
			return t("{quien} tira: {tiradas}", {
				quien: who,
				tiradas: c.tiradas.map((x) => `d${x.caras}=${x.valor}`).join(", "),
			});
		case "monedas":
			return t("{quien} lanza monedas: {resultado}", {
				quien: who,
				resultado: c.lanzamientos
					.map((l) => l.map((x) => (x ? t("cara") : t("cruz"))).join("/"))
					.join(", "),
			});
		case "dadoPlanar":
			return t("{quien} tira el dado planar: {cara}", {
				quien: who,
				cara: c.cara === "planeswalk" ? t("Planeswalk") : c.cara === "caos" ? t("Caos") : t("Nada"),
			});
		case "restaurar":
			return c.deshecho === null
				? t("{quien} empieza otra partida", { quien: who })
				: t("{quien} deshace", { quien: who });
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
			: t("{quien} deja de mirar la mano de {a}", { quien: who, a: from });
	}
	if (a.que === "decidirSparring") {
		return a.decision === "aceptar"
			? t("{quien} resuelve la reacción del fantasma", { quien: who })
			: a.decision === "teniaRespuesta"
				? t("{quien} tenía respuesta para el fantasma", { quien: who })
				: t("{quien} dice que la reacción del fantasma no aplica", { quien: who });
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
	if (a.que === "atarNota" && a.carta === null) return t("{quien} suelta una nota", vars);
	if (a.que === "quitarFlecha" && a.de.tipo === "carta")
		return t("{quien} quita la flecha de {de}", {
			quien: who,
			de: cardName(m, a.de.id, t, markup),
		});
	if (a.que === "flecha" && a.de.tipo === "carta") {
		const from = cardName(m, a.de.id, t, markup);
		const isAttack = a.tipo === "ataque";
		if (a.a.tipo === "fantasma" || a.a.tipo === "otroFantasma")
			return isAttack
				? t("{quien} ataca al fantasma con {de}", { quien: who, de: from })
				: t("{quien} señala al fantasma con {de}", { quien: who, de: from });
		if (a.a.tipo === "jugador") {
			const toWhom = m.jugadores[a.a.id]?.nombre ?? "?";
			return isAttack
				? t("{quien} ataca a {a} con {de}", { quien: who, a: toWhom, de: from })
				: t("{quien} señala a {a} con {de}", { quien: who, a: toWhom, de: from });
		}
		const target = cardName(m, a.a.id, t, markup);
		return isAttack
			? t("{quien} ataca a {objetivo} con {de}", { quien: who, objetivo: target, de: from })
			: t("{quien} señala {objetivo} con {de}", { quien: who, objetivo: target, de: from });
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
		return t("{quien} toma el control de {cartas} hasta el final del turno", vars);
	}
	if (a.que === "eliminar") vars.a = m.jugadores[a.jugador]?.nombre ?? "?";
	if (a.que === "pasarTurno" && time) {
		return t("{quien} pasa el turno tras {tiempo}", { quien: who, tiempo: time });
	}
	const singular = vars.n === 1 ? SINGULAR_PHRASES[a.que] : undefined;
	return t(singular ?? PHRASES[a.que], vars);
}
