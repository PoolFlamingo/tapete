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
 * **What is done with the cards**, in one place: the menus, keyboard shortcuts
 * and dragging call these functions. Each one acts on the selection if the card
 * is in it (`actionTargets`).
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

/** Attaches `id` to `a` and, if due, offers its bonus (`offerBonus`). */
export async function attach(id: CardId, a: CardId) {
	if (await perform({ que: "adjuntar", carta: id, a })) offerBonus(id, a);
}

const signed = (n: number) => (n >= 0 ? `+${n}` : `${n}`);

/**
 * After attaching an aura or equipment with a fixed "+N/+N" ("Equipped creature
 * gets +2/+2"), offers to add it to the creature in the "other" row (Settings >
 * Table). The engine does not add it by itself: many make it conditional and the
 * player decides.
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

/** Shows these cards (the clicked one and its selection) to everyone, or only to one player. */
export function show(id: CardId, a?: PlayerId) {
	const ids = actionTargets(id);
	return a === undefined
		? perform({ que: "mostrarATodos", cartas: ids })
		: perform({ que: "revelarA", cartas: ids, a: [a] });
}

/** Covers them again. */
export function stopShowing(id: CardId) {
	return perform({ que: "dejarDeMostrar", cartas: actionTargets(id) });
}

/** The shortcut: shows it to everyone, or covers it if already shown. */
export function toggleShown(id: CardId) {
	const c = card(id);
	// Only yours (the engine rejects the rest): what someone else shows you is not passed on or covered.
	if (!c || !showsIt(useTable.getState(), c)) return;
	return c.revelada ? stopShowing(id) : show(id);
}

/** Gives control of these cards (with what they carry) to another player. */
export function giveControl(ids: CardId[], a: PlayerId) {
	return perform({ que: "darControl", cartas: ids, a });
}

/** Takes control of what another controls, forever or until end of turn. */
export function takeControl(ids: CardId[], untilEndOfTurn = false) {
	return perform({ que: "tomarControl", cartas: ids, hastaFinDeTurno: untilEndOfTurn });
}

export function arrow(
	id: CardId,
	kind: "ataque" | "objetivo" = "ataque",
	/** With several chosen, have them all attack the same target (otherwise, just this one). */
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
	// The clicked one, the base.
	return perform({ que: "amontonar", cartas: [id, ...ids.filter((x) => x !== id)] });
}

// ── Library ──

/**
 * The player does it in their own zones or, if they are another player's, **on
 * their behalf** (`porJugador`: make them draw, mill, shuffle, exile their
 * graveyard…), as if they did it. At a table each one can do whatever they want.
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

/** Looks at `from`'s library (by default, your own; someone else's, Gonti, Lantern…). */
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

/** Searches `from`'s library (someone else's: Bribery, Praetor's Grasp…). */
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

/** Looks (or stops looking) at another player's hand. */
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
