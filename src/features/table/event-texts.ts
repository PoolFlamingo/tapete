import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { Destination } from "@/bindings/Destination";
import type { Event } from "@/bindings/Event";
import type { SharedZone } from "@/bindings/SharedZone";
import type { TableStep } from "@/bindings/TableStep";
import type { Zone } from "@/bindings/Zone";
import { markForTranslation } from "@/components/language-provider";
import type { Table } from "@/stores/table-store";
import { effectName } from "./combat-names";
import { logName } from "./counters";
import { fightingGhosts, seatName } from "./ghosts/logic";
import { ghostTurnsText } from "./ghosts/texts";
import { givesText, targetsText } from "./linked/names";
import { costText, doneText } from "./loyalty/logic";
import { ghostName } from "./mobile/life-logic";
import { logLine } from "./sparring/texts";

type T = (source: string, vars?: Record<string, string | number>) => string;

/**
 * **The log in words**: each event arrives as data (`Change`) and here it is
 * written with `t()` in the interface language. Rust never writes prose. What is
 * hidden is written according to who is viewing: "draws 2 cards", never which; a
 * card that is not visible is "a card".
 */

/** The actions and their phrase (with `{who}` and the rest). */
export const PHRASES: Record<Action["type"], string> = {
	move: markForTranslation("{who} moves {cards} {destination}"),
	tap: markForTranslation("{who} taps or untaps {cards}"),
	faceDown: markForTranslation("{who} turns {cards} face down"),
	switchFace: markForTranslation("{who} transforms {card}"),
	counter: markForTranslation("{who} changes the {kind} counters on {cards} ({delta})"),
	setCounter: markForTranslation("{who} sets {card} to {value} {kind} counters"),
	multiplyCounters: markForTranslation("{who} multiplies the counters on {card}"),
	keywordCounter: markForTranslation("{who} changes {keyword} on {cards}"),
	pt: markForTranslation("{who} changes the power and toughness of {card}"),
	setPt: markForTranslation("{who} changes the power and toughness of {cards}"),
	attackFromPile: markForTranslation("{who} splits the attack of {card}: {what}"),
	plusXPlusY: markForTranslation("{who} gives {x}/{y} to {cards}"),
	label: markForTranslation("{who} changes the labels on {card}"),
	putMarker: markForTranslation("{who} places a marker"),
	moveMarker: markForTranslation("{who} moves a marker"),
	removeMarker: markForTranslation("{who} removes a marker"),
	addNote: markForTranslation("{who} adds a note: “{text}”"),
	editNote: markForTranslation("{who} changes a note: “{text}”"),
	removeNote: markForTranslation("{who} deletes a note"),
	place: markForTranslation("{who} repositions {cards}"),
	noteOnCard: markForTranslation("{who} writes a note on {card}: “{text}”"),
	attachNote: markForTranslation("{who} pins a note to {card}"),
	changePlaymat: markForTranslation("{who} changes their playmat"),
	attach: markForTranslation("{who} attaches {card}"),
	phaseOut: markForTranslation("{who} phases {cards} in or out"),
	doesNotUntap: markForTranslation("{who} changes whether {cards} untaps"),
	highlight: markForTranslation("{who} highlights {cards}"),
	tokenCopy: markForTranslation("{who} creates a copy of {cards}"),
	giveControl: markForTranslation("{who} gives control of {cards} to {player}"),
	takeControl: markForTranslation("{who} takes control of {cards}"),
	perPlayer: markForTranslation("{text} (done by {who})"),
	lookAtHand: markForTranslation("{who} looks at {player}'s hand"),
	abilityOnStack: markForTranslation("{who} puts an ability of {card} on the stack"),
	arrow: markForTranslation("{who} points to a target"),
	removeArrows: markForTranslation("{who} removes their arrows"),
	removeArrow: markForTranslation("{who} removes an arrow"),
	draw: markForTranslation("{who} draws {n} cards"),
	mill: markForTranslation("{who} mills {n} cards"),
	manifest: markForTranslation("{who} manifests {n} cards"),
	exileFromTop: markForTranslation("{who} exiles {n} cards from their library"),
	look: markForTranslation("{who} looks at {n} cards from a library"),
	reorder: markForTranslation("{who} puts back the cards they were looking at"),
	revealTop: markForTranslation("{who} reveals {n} cards from their library"),
	hideTop: markForTranslation("{who} stops revealing the top card"),
	dig: markForTranslation("{who} reveals cards from their library"),
	resolveDig: markForTranslation("{who} decides what to do with the revealed cards"),
	search: markForTranslation("{who} is searching their library"),
	stopLooking: markForTranslation("{who} stops looking at their library"),
	playWithTopRevealed: markForTranslation("{who} toggles playing with the top card revealed"),
	shuffle: markForTranslation("{who} shuffles their library"),
	wheel: markForTranslation("{who} does a wheel"),
	untapAll: markForTranslation("{who} untaps everything"),
	arrange: markForTranslation("{who} arranges their battlefield"),
	createToken: markForTranslation("{who} creates {n} tokens"),
	mulligan: markForTranslation("{who} mulligans"),
	keepHand: markForTranslation("{who} keeps their hand"),
	life: markForTranslation("{player}: {delta} life"),
	lifeToAll: markForTranslation("{who}: {delta} life to everyone"),
	drain: markForTranslation("{who} drains {n}"),
	extort: markForTranslation("{who} extorts {n}"),
	poison: markForTranslation("{player}: {delta} poison"),
	commanderDamage: markForTranslation("{player} takes {delta} commander damage"),
	playerCounter: markForTranslation("{player}: {delta} {kind}"),
	designate: markForTranslation("{who} changes a designation"),
	dayNight: markForTranslation("{who} changes day and night"),
	castCount: markForTranslation("{who} changes how many times {card} has been cast"),
	noExtraCost: markForTranslation("{who} changes the tax of {card}"),
	revealHand: markForTranslation("{who} toggles revealing their hand"),
	revealTo: markForTranslation("{who} shows {cards}"),
	showEveryone: markForTranslation("{who} shows {cards} to everyone"),
	stopShowing: markForTranslation("{who} stops showing {cards}"),
	playFaceDown: markForTranslation("{who} plays a card face down"),
	discard: markForTranslation("{who} discards"),
	eliminate: markForTranslation("{player} is out of the game"),
	concede: markForTranslation("{who} concedes"),
	ghostLife: markForTranslation("Ghost: {delta} life"),
	ghostCommanderDamage: markForTranslation("The ghost takes {delta} commander damage"),
	ghostPoison: markForTranslation("Ghost: {delta} poison"),
	showGhost: markForTranslation("{who} toggles the ghost's visibility"),
	addGhost: markForTranslation("{who} adds a ghost"),
	removeGhost: markForTranslation("{who} removes ghost {i}"),
	otherGhostLife: markForTranslation("Ghost {i}: {delta} life"),
	otherGhostCommanderDamage: markForTranslation("Ghost {i} takes {delta} commander damage"),
	otherGhostPoison: markForTranslation("Ghost {i}: {delta} poison"),
	signal: markForTranslation("{who} changes their signal"),
	passTurn: markForTranslation("{who} passes the turn"),
	setStep: markForTranslation("{who} moves to {step}"),
	// A reminder is private to whoever writes it: the log never shows it (`visibleInLog`).
	reminder: markForTranslation("{who} sets a reminder"),
	proliferate: markForTranslation("{who} proliferates"),
	pileLands: markForTranslation("{who} piles their lands by colour"),
	controlTurn: markForTranslation("{who} will control {player}'s next turn"),
	resolveCombat: markForTranslation("{who} confirms the combat"),
	combatEffect: markForTranslation("{who} marks «{effect}» on {player}"),
	link: markForTranslation("{who} links an effect: {what}"),
	loyalty: markForTranslation("{who} uses {card} ({cost})"),
	linkTargets: markForTranslation("{who} changes which cards an effect reaches"),
	linkPause: markForTranslation("{who} pauses an effect"),
	linkEdit: markForTranslation("{who} changes an effect: {what}"),
	unlink: markForTranslation("{who} ends an effect"),
	ghostBlocks: markForTranslation("{ghost} doesn't block"),
	ghostMana: markForTranslation("{who} corrects the lands and rocks of {ghost}"),
	pair: markForTranslation("{who} pairs {card} with {other}"),
	unpair: markForTranslation("{who} unpairs {card}"),
	holdCards: markForTranslation("{who} exiles {cards} until {card} leaves"),
	releaseHold: markForTranslation("{who} gives back what a card was holding"),
	extraTurn: markForTranslation("{player} will take an extra turn"),
	pause: markForTranslation("{who} pauses or resumes the game"),
	skipTurn: markForTranslation("{who} skips {player}'s turn"),
	restart: markForTranslation("{who} starts another game"),
	rollDice: markForTranslation("{who} rolls dice"),
	coin: markForTranslation("{who} flips a coin"),
	planarDie: markForTranslation("{who} rolls the planar die"),
	planeswalk: markForTranslation("{who} planeswalks"),
	setInMotion: markForTranslation("{who} sets a scheme in motion"),
	abandonScheme: markForTranslation("{who} abandons {card}"),
	resolve: markForTranslation("{who} resolves {card}"),
	stackAfter: markForTranslation("{who} puts {card} on the stack"),
	pile: markForTranslation("{who} piles up {cards}"),
	takeFromPile: markForTranslation("{who} takes {n} from the pile"),
	swapPile: markForTranslation("{who} changes a pile ({delta})"),
	detach: markForTranslation("{who} splits a pile"),
	group: markForTranslation("{who} groups {cards}"),
	randomFrom: markForTranslation("{who} takes a card at random"),
	allToBottomRandom: markForTranslation("{who} puts a whole zone on the bottom of their library"),
	shuffleAllIn: markForTranslation("{who} shuffles a whole zone into their library"),
	exileAll: markForTranslation("{who} exiles a whole zone"),
	sparringIntensity: markForTranslation("{who} changes the sparring intensity"),
	decideSparring: markForTranslation("{who} responds to the ghost"),
	chat: markForTranslation("{who}: {text}"),
	quickNotice: markForTranslation("{who} sends an alert"),
	finish: markForTranslation("{who} ends the game"),
	undo: markForTranslation("{who} undoes"),
	redo: markForTranslation("{who} redoes"),
};

/** The ones that count cards, with just one (the source language has no plural). */
const SINGULAR_PHRASES: Partial<Record<Action["type"], string>> = {
	draw: markForTranslation("{who} draws a card"),
	mill: markForTranslation("{who} mills a card"),
	manifest: markForTranslation("{who} manifests a card"),
	exileFromTop: markForTranslation("{who} exiles the top card of their library"),
	look: markForTranslation("{who} looks at a card from a library"),
	revealTop: markForTranslation("{who} reveals the top card of their library"),
	createToken: markForTranslation("{who} creates a token"),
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

export function cardNames(m: Pick<Table, "cards">, ids: CardId[], t: T, markup: boolean): string {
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

/** The names of the steps of the turn (the phases indicator). */
export const STEP_NAMES: Record<TableStep, string> = {
	beginning: markForTranslation("Beginning##step"),
	main1: markForTranslation("Main##step"),
	combat: markForTranslation("Combat"),
	main2: markForTranslation("Main 2##step"),
	end: markForTranslation("End##step"),
};

/** What the names come from; `general`, for the ghosts that fight. */
type Named = Pick<Table, "cards" | "players"> & Partial<Pick<Table, "general">>;

/** The phrase of an event (view of whoever is looking now), with who came to the surface with it. */
export function eventText(ev: Event, m: Named, t: T, markup = false, time?: string): string {
	const text = phraseOf(ev, m, t, markup, time);
	const dealt = ev.change.type === "action" ? (ev.change.dealtDamage ?? []) : [];
	const ghosts = ev.change.type === "action" ? ghostTurnsText(ev.change.ghosts, m, t) : "";
	if (ghosts) return `${text} · ${ghosts}`;
	if (dealt.length === 0) return text;
	return `${text} · ${t("combat damage dealt by {cards}", { cards: cardNames(m, dealt, t, markup) })}`;
}

function phraseOf(ev: Event, m: Named, t: T, markup: boolean, time?: string): string {
	const who = ev.actor.type === "player" ? seatName(m, ev.actor.id, t) : t("The table");
	const c = ev.change;
	switch (c.type) {
		case "dice":
			return t("{who} rolls: {rolls}", {
				who: who,
				rolls: c.rolls.map((x) => `d${x.faces}=${x.value}`).join(", "),
			});
		case "coins":
			return t("{who} flips coins: {result}", {
				who: who,
				result: c.coinFlips
					.map((l) => l.map((x) => (x ? t("heads") : t("tails"))).join("/"))
					.join(", "),
			});
		case "planarDie":
			return t("{who} rolls the planar die: {face}", {
				who: who,
				face:
					c.face === "planeswalk" ? t("Planeswalk") : c.face === "chaos" ? t("Chaos") : t("Blank"),
			});
		case "restore":
			return c.undone === null
				? t("{who} starts another game", { who: who })
				: t("{who} undoes", { who: who });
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
		return t(PHRASES.perPlayer, { text: phraseOf(inner, m, t, markup), who });
	}
	if (a.type === "lookAtHand") {
		const from = m.players[a.from]?.name ?? "?";
		return a.value
			? t(PHRASES.lookAtHand, { who, player: from })
			: t("{who} stops looking at {player}'s hand", { who: who, player: from });
	}
	if (a.type === "decideSparring") {
		return a.decision === "accept"
			? t("{who} resolves the ghost's reaction", { who: who })
			: a.decision === "hadAnswer"
				? t("{who} had an answer for the ghost", { who: who })
				: t("{who} says the ghost's reaction doesn't apply", { who: who });
	}
	const vars: Record<string, string | number> = { who };
	if (a.type === "place")
		vars.cards = cardNames(
			m,
			a.cards.map(([c]) => c),
			t,
			markup,
		);
	else if ("cards" in a && Array.isArray(a.cards)) vars.cards = cardNames(m, a.cards, t, markup);
	if ("card" in a && typeof a.card === "number") vars.card = cardName(m, a.card, t, markup);
	// The cast count and its tax name the commander, not `card`.
	if (a.type === "castCount" || a.type === "noExtraCost")
		vars.card = cardName(m, a.commander, t, markup);
	// With the shared tax the count is of all the commanders: only the tax is said to change.
	if (a.type === "castCount" && m.players[m.cards[a.commander]?.owner ?? -1]?.sharesTax)
		return t(PHRASES.noExtraCost, vars);
	if ("n" in a && typeof a.n === "number") vars.n = a.n;
	if (
		(a.type === "addNote" || a.type === "editNote" || a.type === "noteOnCard") &&
		typeof a.text === "string"
	) {
		vars.text = a.text;
	}
	if (a.type === "setStep") return t(PHRASES.setStep, { who: who, step: t(STEP_NAMES[a.step]) });
	if (a.type === "controlTurn" && a.mode !== "next") {
		const player = m.players[a.player]?.name ?? "?";
		return a.mode === "current"
			? t("{who} takes control of {player}'s turn", { who: who, player: player })
			: t("{who} ends the control of {player}'s turn", { who: who, player: player });
	}
	if (a.type === "noteOnCard" && a.card === null) return t(PHRASES.addNote, vars);
	if (a.type === "attachNote" && a.card === null) return t("{who} unpins a note", vars);
	if (a.type === "removeArrow" && a.from.type === "card")
		return t("{who} removes the arrow from {source}", {
			who: who,
			source: cardName(m, a.from.id, t, markup),
		});
	if (a.type === "arrow" && a.from.type === "card" && a.kind === "block" && a.to.type === "card") {
		return t("{who} blocks {target} with {source}", {
			who: who,
			target: cardName(m, a.to.id, t, markup),
			source: cardName(m, a.from.id, t, markup),
		});
	}
	if (a.type === "attackFromPile") {
		const several = a.parts.some(([to]) => to.type === "otherGhost");
		const what = a.parts.map(([to, n]) => {
			const target =
				to.type === "player"
					? (m.players[to.id]?.name ?? "?")
					: to.type === "card"
						? cardName(m, to.id, t, markup)
						: ghostName(t, to.type === "ghost" ? null : to.id, several ? 1 : 0);
			return `${target} ×${n}`;
		});
		return t(PHRASES.attackFromPile, {
			who,
			card: cardName(m, a.pile, t, markup),
			what: what.join(", "),
		});
	}
	if (a.type === "ghostBlocks" || a.type === "ghostMana") {
		const others = m.general?.extraGhosts?.length ?? (a.ghost.type === "otherGhost" ? 1 : 0);
		const ghost = ghostName(t, a.ghost.type === "otherGhost" ? a.ghost.id : null, others);
		const blocks = c.ghosts?.type === "blocks" ? c.ghosts.blocks : [];
		if (blocks.length === 0) return t(PHRASES[a.type], { who, ghost });
		const what = blocks.map((b) =>
			t("{source} blocks {target}", {
				source: cardName(m, b.blocker, t, markup),
				target: cardName(m, b.attacker, t, markup),
			}),
		);
		return `${ghost}: ${what.join(", ")}`;
	}
	if (a.type === "resolveCombat") return combatLine(a, who, m, t);
	if (a.type === "link" || a.type === "linkEdit") {
		const e = a.effect;
		const what = `${givesText(e.gives, t)} → ${targetsText(e.to, m.cards, t)}`;
		if (a.type === "linkEdit") return t(PHRASES.linkEdit, { who, what });
		return e.source === null
			? t(PHRASES.link, { who, what })
			: t("{who} links an effect to {card}: {what}", {
					who,
					card: cardName(m, e.source, t, markup),
					what,
				});
	}
	if (a.type === "loyalty") {
		const what = a.does.map((x) => doneText(x, m.cards, t)).filter(Boolean);
		const used = { who, card: cardName(m, a.card, t, markup), cost: costText(a.change) };
		return what.length === 0
			? t(PHRASES.loyalty, used)
			: t("{who} uses {card} ({cost}): {what}", { ...used, what: what.join(" · ") });
	}
	if (a.type === "pair") {
		return t(PHRASES.pair, {
			who,
			card: cardName(m, a.card, t, markup),
			other: cardName(m, a.with, t, markup),
		});
	}
	if (a.type === "linkPause" && !a.value) return t("{who} resumes an effect", { who });
	if (a.type === "holdCards") {
		const cards = cardNames(m, a.cards, t, markup);
		if (a.kind === "control") return t("{who} takes control of {cards}", { who, cards });
		return a.source === null
			? t("{who} exiles {cards} for a while", { who, cards })
			: t(PHRASES.holdCards, { who, cards, card: cardName(m, a.source, t, markup) });
	}
	if (a.type === "releaseHold" && !a.back)
		return t("{who} leaves in exile what a card was holding", { who });
	if (a.type === "combatEffect") {
		const effect = effectName(a.effect, t);
		const player = m.players[a.player]?.name ?? "?";
		const shown = a.effect.startsWith("~") ? `${effect} (${t("this turn")})` : effect;
		return a.value
			? t(PHRASES.combatEffect, { who: who, effect: shown, player: player })
			: t("{who} removes «{effect}» from {player}", { who: who, effect: shown, player: player });
	}
	if (a.type === "arrow" && a.from.type === "card") {
		const from = cardName(m, a.from.id, t, markup);
		const isAttack = a.kind === "attack";
		if (a.to.type === "ghost" || a.to.type === "otherGhost")
			return isAttack
				? t("{who} attacks the ghost with {source}", { who: who, source: from })
				: t("{who} targets the ghost with {source}", { who: who, source: from });
		if (a.to.type === "player") {
			const toWhom = m.players[a.to.id]?.name ?? "?";
			return isAttack
				? t("{who} attacks {player} with {source}", { who: who, player: toWhom, source: from })
				: t("{who} targets {player} with {source}", { who: who, player: toWhom, source: from });
		}
		const target = cardName(m, a.to.id, t, markup);
		return isAttack
			? t("{who} attacks {target} with {source}", { who: who, target: target, source: from })
			: t("{who} targets {target} with {source}", { who: who, target: target, source: from });
	}
	// The first ghost is 1; `ghost` counts from the second one.
	if ("ghost" in a && typeof a.ghost === "number") vars.i = a.ghost + 2;
	if ("delta" in a && typeof a.delta === "number")
		vars.delta = a.delta > 0 ? `+${a.delta}` : a.delta;
	if ("player" in a && typeof a.player === "number") vars.player = m.players[a.player]?.name ?? "?";
	if ("kind" in a && typeof a.kind === "string") vars.kind = logName(a.kind, t);
	if (a.type === "move") vars.destination = destination(a.to, t);
	if (a.type === "setCounter") vars.value = a.value;
	if (a.type === "keywordCounter") vars.keyword = logName(a.keyword, t);
	if (a.type === "plusXPlusY") {
		vars.x = a.x;
		vars.y = a.y;
	}
	if (a.type === "createToken") vars.n = a.amount;
	if (a.type === "chat") vars.text = a.text;
	if (a.type === "giveControl") vars.player = seatName(m, a.to, t);
	if (a.type === "takeControl" && a.untilEndOfTurn) {
		return t("{who} takes control of {cards} until end of turn", vars);
	}
	if (a.type === "eliminate") vars.player = m.players[a.player]?.name ?? "?";
	// The ghosts had attacked: this second pass only starts the player's turn.
	if (a.type === "passTurn" && !c.ghosts && fightingGhosts(m.general).length > 0) {
		return t("{who} starts their turn", { who });
	}
	if (a.type === "passTurn" && time) {
		return t("{who} passes the turn after {time}", { who: who, time: time });
	}
	const singular = vars.n === 1 ? SINGULAR_PHRASES[a.type] : undefined;
	return t(singular ?? PHRASES[a.type], vars);
}

/**
 * A confirmed combat in one line: what the defender received and what was gained. The
 * deaths are not written: the engine only proposes them (their controller moves them).
 */
function combatLine(
	a: Extract<Action, { type: "resolveCombat" }>,
	who: string,
	m: Named,
	t: T,
): string {
	const parts: string[] = [];
	for (const h of a.outcome.hits) {
		const name =
			h.to.type === "player"
				? (m.players[h.to.id]?.name ?? "?")
				: h.to.type === "otherGhost"
					? t("Ghost {i}", { i: h.to.id + 2 })
					: t("the ghost");
		const life = h.life + h.commander.filter((c) => c.takesLife).reduce((n, c) => n + c.damage, 0);
		if (life > 0) parts.push(t("{name} loses {n} life", { name: name, n: life }));
		if (h.poison > 0) parts.push(t("{name} gets {n} poison counters", { name: name, n: h.poison }));
	}
	for (const [j, n] of a.outcome.gains) {
		parts.push(t("{name} gains {n} life", { name: seatName(m, j, t), n: n }));
	}
	return parts.length === 0
		? t(PHRASES.resolveCombat, { who: who })
		: t("{who} confirms the combat: {what}", { who: who, what: parts.join(", ") });
}
