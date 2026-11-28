import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Table } from "@/stores/table-store";

/**
 * 🔒 En una partida **local** (varios jugadores en el mismo equipo) todos
 * miran la misma pantalla: la mano de quien no tiene el turno no se enseña
 * (salen sus reversos), para que nadie vea lo que no debe. Con el mulligan en
 * marcha sí, porque cada uno tiene que ver su mano para decidir. En red cada
 * uno solo ve la suya, así que no hace falta. Quien responde fuera de su
 * turno (un instantáneo) la destapa con la cortina (`mostrada`).
 */
export function handHiddenByTurn(
	m: Pick<Table, "general" | "asientos">,
	board: PlayerId,
	online: boolean,
	shown: PlayerId | null = null,
): boolean {
	if (online || m.asientos.length < 2) return false;
	if (m.general?.mulligan != null) return false;
	const active = m.general?.turno.activo;
	return active !== undefined && active !== board && shown !== board;
}

/**
 * Quién puede responder ahora en una partida local: los que no tienen el
 * turno y siguen en juego, en el orden de la mesa a partir del que juega.
 */
export function whoResponds(m: Pick<Table, "general" | "asientos" | "jugadores">): PlayerId[] {
	const active = m.general?.turno.activo;
	const start = active === undefined ? -1 : m.asientos.indexOf(active);
	if (start < 0) return [];
	const n = m.asientos.length;
	const order: PlayerId[] = [];
	for (let k = 1; k < n; k++) {
		const j = m.asientos[(start + k) % n];
		if (j !== undefined && m.jugadores[j]?.eliminado === null) order.push(j);
	}
	return order;
}

/**
 * El deck cuyo tapete se lee de los ajustes para el tablero de `jugador`: el
 * de su asiento, si se sabe. En red solo se sabe el propio (Rust deja vacío el
 * de los demás: el anfitrión y cada invitado, el suyo). Sin él, vale el tapete
 * que la partida preparó para ese jugador, no el mío.
 */
export function boardDeck(deckIds: string[], seats: PlayerId[], player: PlayerId): string | null {
	const i = seats.indexOf(player);
	return i < 0 ? null : deckIds[i] || null;
}

/**
 * A quién pasa a mirar el atajo de responder: desde el del turno, al primero que
 * puede responder; de uno que responde, al siguiente y, tras el último, de
 * vuelta al del turno. Así con varios jugadores se llega a cualquiera.
 */
export function nextToRespond(
	m: Pick<Table, "general" | "asientos" | "jugadores" | "yo">,
): PlayerId | null {
	const active = m.general?.turno.activo;
	const who = whoResponds(m);
	if (m.yo === null || m.yo === active) return who[0] ?? null;
	return who[who.indexOf(m.yo) + 1] ?? active ?? null;
}

/**
 * Una carta del campo que no controlo, con el campo de los demás protegido
 * (`Opciones.campoAjenoProtegido`, en red): Rust no deja tocarla, así que la
 * pantalla ni la arrastra ni ofrece lo que se rechazaría. Solo se mira o se
 * toma el control.
 */
export function othersBattlefield(
	m: Pick<Table, "opciones" | "yo">,
	c: Pick<CardView, "zona" | "controlador">,
): boolean {
	return (
		m.opciones?.campoAjenoProtegido === true &&
		c.zona.tipo === "de" &&
		c.zona.zona === "campo" &&
		c.controlador !== m.yo
	);
}

const PUBLIC_ZONES = new Set(["campo", "cementerio", "exilio", "mando", "planesEnMarcha"]);

/**
 * ¿Puede `m.yo` enseñar o volver a tapar esta carta? La misma regla que
 * `resolver::la_ensena` del motor: la de una mano, biblioteca o banquillo, su
 * dueño; la boca abajo del campo, quien la controla; la boca abajo del exilio,
 * su dueño. Haberla visto no deja pasársela a otros ni taparla.
 */
export function showsIt(
	m: Pick<Table, "opciones" | "yo">,
	c: Pick<CardView, "zona" | "controlador" | "dueno" | "bocaAbajo">,
): boolean {
	if (m.opciones?.todosTocanTodo === true) return true;
	if (c.zona.tipo !== "de") return !c.bocaAbajo;
	if (c.zona.zona === "campo") return !c.bocaAbajo || c.controlador === m.yo;
	if (PUBLIC_ZONES.has(c.zona.zona)) return !c.bocaAbajo || c.dueno === m.yo;
	return c.zona.jugador === m.yo;
}
