import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { ExileMode } from "@/bindings/ExileMode";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Zone } from "@/bindings/Zone";
import { standaloneTranslation as t } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import {
	actionTargets,
	destination,
	moveCards,
	perform,
	positions,
	sharedDestination,
} from "./actions";
import { notifyBonus } from "./bonus-notice";
import { showsIt } from "./privacy";
import { askNumber, useScreen } from "./screen";

/**
 * **Lo que se hace con las cartas**, en un solo sitio: los menús, los atajos
 * de teclado y el arrastre llaman a estas funciones. Cada una actúa sobre la
 * selección si la carta está en ella (`objetivo`).
 */

const card = (id: CardId) => useTable.getState().cartas[id];
const me = () => useTable.getState().yo ?? 0;

export function tap(id: CardId) {
	const ids = actionTargets(id);
	const tapped = !card(id)?.girada;
	return perform({ que: "girar", cartas: ids, girada: tapped });
}

export function turnFaceDown(id: CardId) {
	const c = card(id);
	if (!c) return;
	if (c.zona.tipo === "de" && c.zona.zona === "mano") {
		return perform({ que: "jugarBocaAbajo", carta: id, pos: null });
	}
	return perform({ que: "bocaAbajo", cartas: actionTargets(id), si: !c.bocaAbajo });
}

export function transform(id: CardId) {
	return perform({ que: "cambiarCara", carta: id });
}

export function plusOne(id: CardId, delta: number) {
	return perform({ que: "contador", cartas: actionTargets(id), tipo: "+1/+1", delta });
}

export function moveToZone(id: CardId, zone: Zone, s = positions.arriba) {
	return moveCards(actionTargets(id), destination(zone, s));
}

export function putOnStack(id: CardId) {
	return moveCards(actionTargets(id), sharedDestination("pila"));
}

export function exileFaceDown(id: CardId) {
	const ids = actionTargets(id);
	void moveCards(ids, destination("exilio")).then((ok) => {
		if (ok) void perform({ que: "bocaAbajo", cartas: ids, si: true });
	});
}

export function shuffleIn(id: CardId) {
	return moveCards(actionTargets(id), destination("biblioteca", positions.barajar));
}

export function moveToPosition(id: CardId) {
	askNumber(t("At what position from the top?"), 3, (n) =>
		moveCards(actionTargets(id), destination("biblioteca", positions.xDesdeArriba(n))),
	);
}

export function highlight(id: CardId, color: number | null) {
	return perform({ que: "resaltar", cartas: actionTargets(id), color });
}

export function toggleHighlight(id: CardId) {
	return highlight(id, card(id)?.resaltada == null ? 0 : null);
}

export function copyToken(id: CardId) {
	return perform({ que: "copiaFicha", cartas: actionTargets(id) });
}

export function phaseOut(id: CardId) {
	return perform({ que: "faseFuera", cartas: actionTargets(id), si: !card(id)?.faseFuera });
}

export function doesNotUntap(id: CardId) {
	return perform({ que: "noEndereza", cartas: actionTargets(id), si: !card(id)?.noEndereza });
}

export function detach(id: CardId) {
	return perform({ que: "adjuntar", carta: id, a: null });
}

export function startAttaching(id: CardId) {
	useScreen.getState().setModo({ tipo: "adjuntar", carta: id });
}

/** Adjunta `id` a `a` y, si toca, ofrece su bono (`ofrecerBono`). */
export async function attach(id: CardId, a: CardId) {
	if (await perform({ que: "adjuntar", carta: id, a })) offerBonus(id, a);
}

const signed = (n: number) => (n >= 0 ? `+${n}` : `${n}`);

/**
 * Tras adjuntar un aura o un equipo con un «+N/+N» fijo («Equipped creature
 * gets +2/+2»), ofrece sumarlo a la criatura en la fila «otros» (Ajustes >
 * Mesa). El motor no lo suma solo: muchas lo condicionan y quien juega decide.
 */
export function offerBonus(attachment: CardId, a: CardId) {
	if (!useUi.getState().mesa.ofrecerBono) return;
	const bonus = card(attachment)?.origen?.info.bonoFijo;
	const creature = card(a)?.origen;
	if (!bonus || !creature?.info.esCriatura) return;
	const [x, y] = bonus;
	notifyBonus({
		equipo: card(attachment)?.origen?.nombre ?? "",
		criatura: creature.nombre,
		bono: `${signed(x)}/${signed(y)}`,
		alSumar: () => void perform({ que: "masXMasY", cartas: [a], x, y, fila: "otros" }),
	});
}

/** Enseña estas cartas (la pulsada y su selección) a todos, o solo a un jugador. */
export function show(id: CardId, a?: PlayerId) {
	const ids = actionTargets(id);
	return a === undefined
		? perform({ que: "mostrarATodos", cartas: ids })
		: perform({ que: "revelarA", cartas: ids, a: [a] });
}

/** Vuelve a taparlas. */
export function stopShowing(id: CardId) {
	return perform({ que: "dejarDeMostrar", cartas: actionTargets(id) });
}

/** El atajo: la enseña a todos, o la tapa si ya está enseñada. */
export function toggleShown(id: CardId) {
	const c = card(id);
	// Solo lo tuyo (el motor rechaza lo demás): lo que otro te enseña no se pasa ni se tapa.
	if (!c || !showsIt(useTable.getState(), c)) return;
	return c.revelada ? stopShowing(id) : show(id);
}

/** Da el control de estas cartas (con lo que llevan encima) a otro jugador. */
export function giveControl(ids: CardId[], a: PlayerId) {
	return perform({ que: "darControl", cartas: ids, a });
}

/** Toma el control de lo que controla otro, para siempre o hasta el final del turno. */
export function takeControl(ids: CardId[], untilEndOfTurn = false) {
	return perform({ que: "tomarControl", cartas: ids, hastaFinDeTurno: untilEndOfTurn });
}

export function arrow(
	id: CardId,
	kind: "ataque" | "objetivo" = "ataque",
	/** Con varias elegidas, que ataquen todas al mismo objetivo (si no, solo esta). */
	asGroup = false,
) {
	const together = asGroup ? actionTargets(id).filter((x) => x !== id) : [];
	useScreen.getState().setModo({
		tipo: "flecha",
		de: id,
		flecha: kind,
		...(together.length > 0 && { con: together }),
	});
}

export function inspect(id: CardId) {
	useTable.getState().inspeccionar(id);
}

export function abilityOnStack(id: CardId) {
	useScreen.getState().abrir({
		tipo: "texto",
		titulo: t("Ability on the stack"),
		max: 200,
		hacer: (text) => perform({ que: "habilidadEnPila", carta: id, texto: text }),
	});
}

export function takeFromPile(id: CardId, n = 1) {
	return perform({ que: "sacarDelMonton", monton: id, n });
}

export function pileUp(id: CardId) {
	const ids = actionTargets(id);
	if (ids.length < 2) return;
	// La pulsada, la base.
	return perform({ que: "amontonar", cartas: [id, ...ids.filter((x) => x !== id)] });
}

// ── Biblioteca ──

/**
 * Lo hace quien juega en sus zonas o, si son de otro jugador, **por él**
 * (`porJugador`: que robe, muela, baraje, exilie su cementerio…), como si lo
 * hiciera él. En una mesa cada uno puede hacer lo que quiera.
 */
export function performFor(player: PlayerId | null | undefined, action: Action) {
	return player == null || player === me()
		? perform(action)
		: perform({ que: "porJugador", jugador: player, accion: action });
}

export function drawCards(n = 1, from?: PlayerId) {
	return performFor(from, { que: "robar", n });
}

export function mill(n = 1, from?: PlayerId) {
	return performFor(from, { que: "moler", n });
}

export function exileFromTop(mode: ExileMode, n = 1, from?: PlayerId) {
	return performFor(from, { que: "exiliarDeArriba", n, modo: mode });
}

/** Mira la biblioteca de `de` (de fábrica, la propia; la de otro, Gonti, Lantern…). */
export function look(
	mode: "mirar" | "escrutar" | "vigilar",
	start: "arriba" | "abajo" = "arriba",
	from: PlayerId = me(),
) {
	const title =
		mode === "escrutar"
			? t("Scry how many")
			: mode === "vigilar"
				? t("Surveil how many")
				: start === "arriba"
					? t("Look at how many from the top")
					: t("Look at how many from the bottom");
	askNumber(title, 1, (n) => {
		void perform({ que: "mirar", de: from, n, desde: start }).then((ok) => {
			if (ok) useScreen.getState().abrir({ tipo: "mirar", de: from, n, desde: start, modo: mode });
		});
	});
}

/** Busca en la biblioteca de `de` (la de otro: Bribery, Praetor's Grasp…). */
export function search(filter: "todo" | "tierra" = "todo", from: PlayerId = me()) {
	void perform({ que: "buscar", de: from }).then((ok) => {
		if (ok) useScreen.getState().abrir({ tipo: "buscar", de: from, filtro: filter });
	});
}

export function shuffle(from?: PlayerId) {
	return performFor(from, { que: "barajar" });
}

export function untapAll(from?: PlayerId) {
	return performFor(from, { que: "enderezarTodo" });
}

/** Mira (o deja de mirar) la mano de otro jugador. */
export function lookAtHand(from: PlayerId, on = true) {
	return perform({ que: "mirarMano", de: from, si: on });
}

export function passTurn() {
	return perform({ que: "pasarTurno" });
}

export function undo() {
	return perform({ que: "deshacer", hasta: null });
}

export function redo() {
	return perform({ que: "rehacer" });
}
