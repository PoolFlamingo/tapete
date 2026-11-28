import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { Destination } from "@/bindings/Destination";
import type { Event } from "@/bindings/Event";
import type { SharedZone } from "@/bindings/SharedZone";
import type { Zone } from "@/bindings/Zone";
import { markForTranslation } from "@/components/language-provider";
import type { Table } from "@/stores/table-store";
import { logName } from "./counters";
import { logLine } from "./sparring/texts";

type T = (source: string, vars?: Record<string, string | number>) => string;

/**
 * **The log in words**: each event arrives as data (`Change`) and here it is
 * written with `t()` in the interface language. Rust never writes prose. What is
 * hidden is written according to who is viewing: "draws 2 cards", never which; a
 * card that is not visible is "a card".
 */

/** The actions and their phrase (with `{quien}` and the rest). */
export const PHRASES: Record<Action["type"], string> = {
	move: markForTranslation("{quien} moves {cartas} {destino}"),
	tap: markForTranslation("{quien} taps or untaps {cartas}"),
	faceDown: markForTranslation("{quien} turns {cartas} face down"),
	switchFace: markForTranslation("{quien} transforms {carta}"),
	counter: markForTranslation("{quien} changes the {tipo} counters on {cartas} ({delta})"),
	setCounter: markForTranslation("{quien} sets {carta} to {valor} {tipo} counters"),
	multiplyCounters: markForTranslation("{quien} multiplies the counters on {carta}"),
	keywordCounter: markForTranslation("{quien} changes {palabra} on {cartas}"),
	pt: markForTranslation("{quien} changes the power and toughness of {carta}"),
	plusXPlusY: markForTranslation("{quien} gives {x}/{y} to {cartas}"),
	label: markForTranslation("{quien} changes the labels on {carta}"),
	putMarker: markForTranslation("{quien} places a marker"),
	moveMarker: markForTranslation("{quien} moves a marker"),
	removeMarker: markForTranslation("{quien} removes a marker"),
	addNote: markForTranslation("{quien} adds a note: “{texto}”"),
	editNote: markForTranslation("{quien} changes a note: “{texto}”"),
	removeNote: markForTranslation("{quien} deletes a note"),
	place: markForTranslation("{quien} repositions {cartas}"),
	noteOnCard: markForTranslation("{quien} writes a note on {carta}: “{texto}”"),
	attachNote: markForTranslation("{quien} pins a note to {carta}"),
	changePlaymat: markForTranslation("{quien} changes their playmat"),
	attach: markForTranslation("{quien} attaches {carta}"),
	phaseOut: markForTranslation("{quien} phases {cartas} in or out"),
	doesNotUntap: markForTranslation("{quien} changes whether {cartas} untaps"),
	highlight: markForTranslation("{quien} highlights {cartas}"),
	tokenCopy: markForTranslation("{quien} creates a copy of {cartas}"),
	giveControl: markForTranslation("{quien} gives control of {cartas} to {a}"),
	takeControl: markForTranslation("{quien} takes control of {cartas}"),
	perPlayer: markForTranslation("{texto} ({quien} lo hace)"),
	lookAtHand: markForTranslation("{quien} looks at {a}'s hand"),
	abilityOnStack: markForTranslation("{quien} puts an ability of {carta} on the stack"),
	arrow: markForTranslation("{quien} points to a target"),
	removeArrows: markForTranslation("{quien} removes their arrows"),
	removeArrow: markForTranslation("{quien} removes an arrow"),
	draw: markForTranslation("{quien} draws {n} cards"),
	mill: markForTranslation("{quien} mills {n} cards"),
	manifest: markForTranslation("{quien} manifests {n} cards"),
	exileFromTop: markForTranslation("{quien} exiles {n} cards from their library"),
	look: markForTranslation("{quien} looks at {n} cards from a library"),
	reorder: markForTranslation("{quien} puts back the cards they were looking at"),
	revealTop: markForTranslation("{quien} reveals {n} cards from their library"),
	hideTop: markForTranslation("{quien} stops revealing the top card"),
	dig: markForTranslation("{quien} reveals cards from their library"),
	resolveDig: markForTranslation("{quien} decides what to do with the revealed cards"),
	search: markForTranslation("{quien} is searching their library"),
	stopLooking: markForTranslation("{quien} stops looking at their library"),
	playWithTopRevealed: markForTranslation("{quien} toggles playing with the top card revealed"),
	shuffle: markForTranslation("{quien} shuffles their library"),
	wheel: markForTranslation("{quien} does a wheel"),
	untapAll: markForTranslation("{quien} untaps everything"),
	arrange: markForTranslation("{quien} arranges their battlefield"),
	createToken: markForTranslation("{quien} creates {n} tokens"),
	mulligan: markForTranslation("{quien} mulligans"),
	keepHand: markForTranslation("{quien} keeps their hand"),
	life: markForTranslation("{a}: {delta} life"),
	lifeToAll: markForTranslation("{quien}: {delta} life to everyone"),
	drain: markForTranslation("{quien} drains {n}"),
	extort: markForTranslation("{quien} extorts {n}"),
	poison: markForTranslation("{a}: {delta} poison"),
	commanderDamage: markForTranslation("{a} takes {delta} commander damage"),
	playerCounter: markForTranslation("{a}: {delta} {tipo}"),
	designate: markForTranslation("{quien} changes a designation"),
	dayNight: markForTranslation("{quien} changes day and night"),
	castCount: markForTranslation("{quien} changes how many times {carta} has been cast"),
	noExtraCost: markForTranslation("{quien} changes the tax of {carta}"),
	revealHand: markForTranslation("{quien} toggles revealing their hand"),
	revealTo: markForTranslation("{quien} shows {cartas}"),
	showEveryone: markForTranslation("{quien} shows {cartas} to everyone"),
	stopShowing: markForTranslation("{quien} stops showing {cartas}"),
	playFaceDown: markForTranslation("{quien} plays a card face down"),
	discard: markForTranslation("{quien} discards"),
	eliminate: markForTranslation("{a} is out of the game"),
	concede: markForTranslation("{quien} concedes"),
	ghostLife: markForTranslation("Ghost: {delta} life"),
	ghostCommanderDamage: markForTranslation("The ghost takes {delta} commander damage"),
	ghostPoison: markForTranslation("Ghost: {delta} poison"),
	showGhost: markForTranslation("{quien} toggles the ghost's visibility"),
	addGhost: markForTranslation("{quien} adds a ghost"),
	removeGhost: markForTranslation("{quien} removes ghost {i}"),
	otherGhostLife: markForTranslation("Ghost {i}: {delta} life"),
	otherGhostCommanderDamage: markForTranslation("Ghost {i} takes {delta} commander damage"),
	otherGhostPoison: markForTranslation("Ghost {i}: {delta} poison"),
	signal: markForTranslation("{quien} changes their signal"),
	passTurn: markForTranslation("{quien} passes the turn"),
	extraTurn: markForTranslation("{a} will take an extra turn"),
	pause: markForTranslation("{quien} pauses or resumes the game"),
	skipTurn: markForTranslation("{quien} skips {a}'s turn"),
	restart: markForTranslation("{quien} starts another game"),
	rollDice: markForTranslation("{quien} rolls dice"),
	coin: markForTranslation("{quien} flips a coin"),
	planarDie: markForTranslation("{quien} rolls the planar die"),
	planeswalk: markForTranslation("{quien} planeswalks"),
	setInMotion: markForTranslation("{quien} sets a scheme in motion"),
	abandonScheme: markForTranslation("{quien} abandons {carta}"),
	resolve: markForTranslation("{quien} resolves {carta}"),
	stackAfter: markForTranslation("{quien} puts {carta} on the stack"),
	pile: markForTranslation("{quien} piles up {cartas}"),
	takeFromPile: markForTranslation("{quien} takes {n} from the pile"),
	swapPile: markForTranslation("{quien} changes a pile ({delta})"),
	detach: markForTranslation("{quien} splits a pile"),
	group: markForTranslation("{quien} groups {cartas}"),
	randomFrom: markForTranslation("{quien} takes a card at random"),
	allToBottomRandom: markForTranslation("{quien} puts a whole zone on the bottom of their library"),
	shuffleAllIn: markForTranslation("{quien} shuffles a whole zone into their library"),
	exileAll: markForTranslation("{quien} exiles a whole zone"),
	sparringIntensity: markForTranslation("{quien} changes the sparring intensity"),
	decideSparring: markForTranslation("{quien} responds to the ghost"),
	chat: markForTranslation("{quien}: {texto}"),
	quickNotice: markForTranslation("{quien} sends an alert"),
	finish: markForTranslation("{quien} ends the game"),
	undo: markForTranslation("{quien} undoes"),
	redo: markForTranslation("{quien} redoes"),
};

/** The ones that count cards, with just one (the source language has no plural). */
const SINGULAR_PHRASES: Partial<Record<Action["type"], string>> = {
	draw: markForTranslation("{quien} draws a card"),
	mill: markForTranslation("{quien} mills a card"),
	manifest: markForTranslation("{quien} manifests a card"),
	exileFromTop: markForTranslation("{quien} exiles the top card of their library"),
	look: markForTranslation("{quien} looks at a card from a library"),
	revealTop: markForTranslation("{quien} reveals the top card of their library"),
	createToken: markForTranslation("{quien} creates a token"),
};

const DESTINATIONS: Record<Zone | SharedZone, string> = {
	library: markForTranslation("to the library"),
	hand: markForTranslation("to the hand"),
	battlefield: markForTranslation("onto the battlefield"),
	graveyard: markForTranslation("to the graveyard"),
	exile: markForTranslation("into exile"),
	command: markForTranslation("to the command zone"),
	sideboard: markForTranslation("to the sideboard"),
	schemes: markForTranslation("to the schemes"),
	ongoingSchemes: markForTranslation("to the ongoing schemes"),
	stack: markForTranslation("onto the stack"),
	planes: markForTranslation("to the planes"),
	activePlane: markForTranslation("to the active plane"),
};

/** Marks that wrap a card's name when the text is requested in parts. */
const OPEN_MARK = "\u0001";
const MIDDLE_MARK = "\u0002";
const CLOSE_MARK = "\u0003";
/** Those of a ghost's card, which is not on the table and is pointed out by its name. */
const OPEN_GHOST_MARK = "\u0004";
const CLOSE_GHOST_MARK = "\u0005";

function cardName(m: Pick<Table, "cards">, id: CardId, t: T, markup: boolean): string {
	const name = m.cards[id]?.origin?.name;
	if (!name) return t("a card");
	return markup ? `${OPEN_MARK}${id}${MIDDLE_MARK}${name}${CLOSE_MARK}` : name;
}

function cardNames(m: Pick<Table, "cards">, ids: CardId[], t: T, markup: boolean): string {
	if (ids.length > 3) return t("{n} cards", { n: ids.length });
	return ids.map((id) => cardName(m, id, t, markup)).join(", ");
}

/** A part of a log phrase: loose text or the name of a card that can be seen. */
export type TextPart = string | { card: CardId; name: string } | { ghost: string };

/** Splits a text written with `markup` into its parts (the card names apart). */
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
			pieces.push({ ghost: rest.slice(f + 1, z) });
			rest = rest.slice(z + 1);
			continue;
		}
		const z = a < 0 ? -1 : rest.indexOf(CLOSE_MARK, a);
		if (a < 0 || z < 0) break;
		const midpoint = rest.indexOf(MIDDLE_MARK, a);
		if (midpoint < 0 || midpoint > z) break;
		if (a > 0) pieces.push(rest.slice(0, a));
		pieces.push({
			card: Number(rest.slice(a + 1, midpoint)),
			name: rest.slice(midpoint + 1, z),
		});
		rest = rest.slice(z + 1);
	}
	if (rest) pieces.push(rest);
	return pieces;
}

function destination(d: Destination, t: T): string {
	return t(DESTINATIONS[d.zone.zone] ?? "");
}

/** The phrase of an event (view of whoever is looking now). */
export function eventText(
	ev: Event,
	m: Pick<Table, "cards" | "players">,
	t: T,
	markup = false,
	time?: string,
): string {
	const who = ev.actor.type === "player" ? (m.players[ev.actor.id]?.name ?? "?") : t("The table");
	const c = ev.change;
	switch (c.type) {
		case "dice":
			return t("{quien} rolls: {tiradas}", {
				quien: who,
				tiradas: c.rolls.map((x) => `d${x.faces}=${x.value}`).join(", "),
			});
		case "coins":
			return t("{quien} flips coins: {resultado}", {
				quien: who,
				resultado: c.castCount
					.map((l) => l.map((x) => (x ? t("heads") : t("tails"))).join("/"))
					.join(", "),
			});
		case "planarDie":
			return t("{quien} rolls the planar die: {cara}", {
				quien: who,
				cara:
					c.face === "planeswalk" ? t("Planeswalk") : c.face === "chaos" ? t("Chaos") : t("Blank"),
			});
		case "restore":
			return c.undone === null
				? t("{quien} starts another game", { quien: who })
				: t("{quien} undoes", { quien: who });
		case "sparring": {
			const r = c.reaction;
			return logLine(
				r,
				r.target.length > 0 ? cardNames(m, r.target, t, markup) : "",
				t,
				markup ? `${OPEN_GHOST_MARK}${r.card.name}${CLOSE_GHOST_MARK}` : r.card.name,
			);
		}
		case "action":
			break;
	}
	const a = c.action;
	if (a.type === "perPlayer") {
		// "Bob draws 2 cards (done by Ana)".
		const inner: Event = {
			...ev,
			actor: { type: "player", id: a.player },
			change: { ...c, action: a.action },
		};
		return t(PHRASES.perPlayer, { texto: eventText(inner, m, t, markup), quien: who });
	}
	if (a.type === "lookAtHand") {
		const from = m.players[a.from]?.name ?? "?";
		return a.value
			? t(PHRASES.lookAtHand, { quien: who, a: from })
			: t("{quien} stops looking at {a}'s hand", { quien: who, a: from });
	}
	if (a.type === "decideSparring") {
		return a.decision === "accept"
			? t("{quien} resolves the ghost's reaction", { quien: who })
			: a.decision === "hadAnswer"
				? t("{quien} had an answer for the ghost", { quien: who })
				: t("{quien} says the ghost's reaction doesn't apply", { quien: who });
	}
	const vars: Record<string, string | number> = { quien: who };
	if (a.type === "place")
		vars.cartas = cardNames(
			m,
			a.cards.map(([c]) => c),
			t,
			markup,
		);
	else if ("cards" in a && Array.isArray(a.cards)) vars.cartas = cardNames(m, a.cards, t, markup);
	if ("card" in a && typeof a.card === "number") vars.carta = cardName(m, a.card, t, markup);
	if ("n" in a && typeof a.n === "number") vars.n = a.n;
	if (
		(a.type === "addNote" || a.type === "editNote" || a.type === "noteOnCard") &&
		typeof a.text === "string"
	) {
		vars.texto = a.text;
	}
	if (a.type === "noteOnCard" && a.card === null) return t(PHRASES.addNote, vars);
	if (a.type === "attachNote" && a.card === null) return t("{quien} unpins a note", vars);
	if (a.type === "removeArrow" && a.from.type === "card")
		return t("{quien} removes the arrow from {de}", {
			quien: who,
			de: cardName(m, a.from.id, t, markup),
		});
	if (a.type === "arrow" && a.from.type === "card") {
		const from = cardName(m, a.from.id, t, markup);
		const isAttack = a.kind === "attack";
		if (a.to.type === "ghost" || a.to.type === "otherGhost")
			return isAttack
				? t("{quien} attacks the ghost with {de}", { quien: who, de: from })
				: t("{quien} targets the ghost with {de}", { quien: who, de: from });
		if (a.to.type === "player") {
			const toWhom = m.players[a.to.id]?.name ?? "?";
			return isAttack
				? t("{quien} attacks {a} with {de}", { quien: who, a: toWhom, de: from })
				: t("{quien} targets {a} with {de}", { quien: who, a: toWhom, de: from });
		}
		const target = cardName(m, a.to.id, t, markup);
		return isAttack
			? t("{quien} attacks {objetivo} with {de}", { quien: who, objetivo: target, de: from })
			: t("{quien} targets {objetivo} with {de}", { quien: who, objetivo: target, de: from });
	}
	// The first ghost is 1; `fantasma` counts from the second one.
	if ("ghost" in a && typeof a.ghost === "number") vars.i = a.ghost + 2;
	if ("delta" in a && typeof a.delta === "number")
		vars.delta = a.delta > 0 ? `+${a.delta}` : a.delta;
	if ("player" in a && typeof a.player === "number") vars.a = m.players[a.player]?.name ?? "?";
	if ("kind" in a && typeof a.kind === "string") vars.tipo = logName(a.kind, t);
	if (a.type === "move") vars.destino = destination(a.to, t);
	if (a.type === "setCounter") vars.valor = a.value;
	if (a.type === "keywordCounter") vars.palabra = logName(a.keyword, t);
	if (a.type === "plusXPlusY") {
		vars.x = a.x;
		vars.y = a.y;
	}
	if (a.type === "createToken") vars.n = a.amount;
	if (a.type === "chat") vars.texto = a.text;
	if (a.type === "giveControl") vars.a = m.players[a.to]?.name ?? "?";
	if (a.type === "takeControl" && a.untilEndOfTurn) {
		return t("{quien} takes control of {cartas} until end of turn", vars);
	}
	if (a.type === "eliminate") vars.a = m.players[a.player]?.name ?? "?";
	if (a.type === "passTurn" && time) {
		return t("{quien} passes the turn after {tiempo}", { quien: who, tiempo: time });
	}
	const singular = vars.n === 1 ? SINGULAR_PHRASES[a.type] : undefined;
	return t(singular ?? PHRASES[a.type], vars);
}
