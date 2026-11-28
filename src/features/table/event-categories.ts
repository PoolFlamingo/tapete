import type { Action } from "@/bindings/Action";
import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";

/**
 * **Which category each log event belongs to**: it gives each line's icon and
 * color. A `Record` over `Action["que"]` and `Change["tipo"]` forces every new
 * variant to be classified (the compiler warns) and a test checks that it also
 * has a phrase.
 */
export type EventCategory =
	| "mover"
	| "girar"
	| "contadores"
	| "vida"
	| "mando"
	| "biblioteca"
	| "turno"
	| "azar"
	| "chat"
	| "fin"
	| "sparring"
	| "deshacer"
	| "otro";

export const ACTION_CATEGORIES: Record<Action["que"], EventCategory> = {
	mover: "mover",
	girar: "girar",
	bocaAbajo: "girar",
	cambiarCara: "girar",
	contador: "contadores",
	fijarContador: "contadores",
	multiplicarContadores: "contadores",
	contadorClave: "contadores",
	pt: "contadores",
	masXMasY: "contadores",
	etiqueta: "contadores",
	ponerBolita: "otro",
	moverBolita: "otro",
	quitarBolita: "otro",
	ponerNota: "otro",
	editarNota: "otro",
	quitarNota: "otro",
	notaEnCarta: "otro",
	colocar: "mover",
	atarNota: "otro",
	cambiarTapete: "otro",
	adjuntar: "mover",
	faseFuera: "girar",
	noEndereza: "girar",
	resaltar: "otro",
	copiaFicha: "mover",
	darControl: "mover",
	tomarControl: "mover",
	porJugador: "otro",
	mirarMano: "biblioteca",
	habilidadEnPila: "mover",
	flecha: "otro",
	quitarFlechas: "otro",
	quitarFlecha: "otro",
	robar: "biblioteca",
	moler: "biblioteca",
	manifestar: "biblioteca",
	exiliarDeArriba: "biblioteca",
	mirar: "biblioteca",
	ordenar: "biblioteca",
	revelarArriba: "biblioteca",
	ocultarArriba: "biblioteca",
	excavar: "biblioteca",
	resolverExcavacion: "biblioteca",
	buscar: "biblioteca",
	dejarDeMirar: "biblioteca",
	deArribaRevelada: "biblioteca",
	barajar: "biblioteca",
	rueda: "biblioteca",
	enderezarTodo: "girar",
	organizar: "otro",
	crearFicha: "mover",
	mulligan: "biblioteca",
	quedarseCon: "biblioteca",
	vida: "vida",
	vidaATodos: "vida",
	drenar: "vida",
	extorsion: "vida",
	veneno: "vida",
	danoComandante: "mando",
	contadorJugador: "vida",
	designar: "otro",
	diaNoche: "otro",
	lanzamientos: "contadores",
	sinCosteExtra: "contadores",
	revelarMano: "biblioteca",
	revelarA: "biblioteca",
	mostrarATodos: "biblioteca",
	dejarDeMostrar: "biblioteca",
	jugarBocaAbajo: "mover",
	descartar: "mover",
	eliminar: "fin",
	conceder: "fin",
	vidaFantasma: "sparring",
	danoComandanteFantasma: "sparring",
	venenoFantasma: "sparring",
	verFantasma: "sparring",
	anadirFantasma: "sparring",
	quitarFantasma: "sparring",
	vidaOtroFantasma: "sparring",
	danoComandanteOtroFantasma: "sparring",
	venenoOtroFantasma: "sparring",
	senal: "chat",
	pasarTurno: "turno",
	turnoExtra: "turno",
	pausar: "turno",
	saltarTurno: "turno",
	reiniciar: "fin",
	tirarDados: "azar",
	moneda: "azar",
	dadoPlanar: "azar",
	planeswalk: "mover",
	ponerEnMarcha: "mover",
	abandonarPlan: "mover",
	resolver: "mover",
	apilarDespues: "mover",
	amontonar: "mover",
	sacarDelMonton: "mover",
	cambiarMonton: "mover",
	separar: "mover",
	agrupar: "mover",
	alAzarDe: "azar",
	todoAlFondoAlAzar: "biblioteca",
	barajarTodoDentro: "biblioteca",
	exiliarTodo: "mover",
	intensidadSparring: "sparring",
	decidirSparring: "sparring",
	chat: "chat",
	aviso: "chat",
	terminar: "fin",
	deshacer: "deshacer",
	rehacer: "deshacer",
};

export const CHANGE_CATEGORIES: Record<Change["tipo"], EventCategory | null> = {
	/** The action: the category is given by each `Action`. */
	accion: null,
	dados: "azar",
	monedas: "azar",
	dadoPlanar: "azar",
	restaurar: "deshacer",
	sparring: "sparring",
};

export function eventCategory(ev: Event): EventCategory {
	const c = ev.cambio;
	if (c.tipo === "accion") {
		// What was done by another player counts as what was done.
		const a = c.accion.que === "porJugador" ? c.accion.accion : c.accion;
		return ACTION_CATEGORIES[a.que];
	}
	if (c.tipo === "restaurar" && c.deshecho === null) return "fin";
	return CHANGE_CATEGORIES[c.tipo] ?? "otro";
}
