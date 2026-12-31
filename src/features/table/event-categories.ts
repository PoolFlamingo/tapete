import type { Action } from "@/bindings/Action";
import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";

/**
 * **Which category each log event belongs to**: it gives each line's icon and
 * color. A `Record` over `Action["type"]` and `Change["type"]` forces every new
 * variant to be classified (the compiler warns) and a test checks that it also
 * has a phrase.
 */
export type EventCategory =
	| "move"
	| "tap"
	| "counters"
	| "life"
	| "command"
	| "library"
	| "turn"
	| "random"
	| "chat"
	| "end"
	| "sparring"
	| "undo"
	| "other";

export const ACTION_CATEGORIES: Record<Action["type"], EventCategory> = {
	move: "move",
	tap: "tap",
	faceDown: "tap",
	switchFace: "tap",
	counter: "counters",
	setCounter: "counters",
	multiplyCounters: "counters",
	keywordCounter: "counters",
	pt: "counters",
	setPt: "counters",
	attackFromPile: "other",
	pair: "counters",
	unpair: "counters",
	loyalty: "counters",
	plusXPlusY: "counters",
	label: "counters",
	putMarker: "other",
	moveMarker: "other",
	removeMarker: "other",
	addNote: "other",
	editNote: "other",
	removeNote: "other",
	noteOnCard: "other",
	place: "move",
	attachNote: "other",
	changePlaymat: "other",
	attach: "move",
	phaseOut: "tap",
	doesNotUntap: "tap",
	highlight: "other",
	tokenCopy: "move",
	giveControl: "move",
	takeControl: "move",
	perPlayer: "other",
	lookAtHand: "library",
	abilityOnStack: "move",
	arrow: "other",
	removeArrows: "other",
	removeArrow: "other",
	draw: "library",
	mill: "library",
	manifest: "library",
	exileFromTop: "library",
	look: "library",
	reorder: "library",
	revealTop: "library",
	hideTop: "library",
	dig: "library",
	resolveDig: "library",
	search: "library",
	stopLooking: "library",
	playWithTopRevealed: "library",
	shuffle: "library",
	wheel: "library",
	untapAll: "tap",
	arrange: "other",
	createToken: "move",
	mulligan: "library",
	keepHand: "library",
	life: "life",
	lifeToAll: "life",
	drain: "life",
	extort: "life",
	poison: "life",
	commanderDamage: "command",
	playerCounter: "life",
	designate: "other",
	dayNight: "other",
	castCount: "counters",
	noExtraCost: "counters",
	revealHand: "library",
	revealTo: "library",
	showEveryone: "library",
	stopShowing: "library",
	playFaceDown: "move",
	discard: "move",
	eliminate: "end",
	concede: "end",
	ghostLife: "sparring",
	ghostCommanderDamage: "sparring",
	ghostPoison: "sparring",
	showGhost: "sparring",
	ghostBlocks: "sparring",
	ghostMana: "sparring",
	addGhost: "sparring",
	removeGhost: "sparring",
	otherGhostLife: "sparring",
	otherGhostCommanderDamage: "sparring",
	otherGhostPoison: "sparring",
	signal: "chat",
	passTurn: "turn",
	setStep: "turn",
	reminder: "other",
	proliferate: "counters",
	pileLands: "move",
	controlTurn: "turn",
	resolveCombat: "life",
	combatEffect: "other",
	link: "counters",
	linkTargets: "counters",
	linkPause: "counters",
	linkEdit: "counters",
	unlink: "counters",
	holdCards: "move",
	releaseHold: "move",
	extraTurn: "turn",
	pause: "turn",
	skipTurn: "turn",
	restart: "end",
	rollDice: "random",
	coin: "random",
	planarDie: "random",
	planeswalk: "move",
	setInMotion: "move",
	abandonScheme: "move",
	resolve: "move",
	stackAfter: "move",
	pile: "move",
	takeFromPile: "move",
	swapPile: "move",
	detach: "move",
	group: "move",
	randomFrom: "random",
	allToBottomRandom: "library",
	shuffleAllIn: "library",
	exileAll: "move",
	sparringIntensity: "sparring",
	decideSparring: "sparring",
	chat: "chat",
	quickNotice: "chat",
	finish: "end",
	undo: "undo",
	redo: "undo",
};

export const CHANGE_CATEGORIES: Record<Change["type"], EventCategory | null> = {
	/** The action: the category is given by each `Action`. */
	action: null,
	dice: "random",
	coins: "random",
	planarDie: "random",
	restore: "undo",
	sparring: "sparring",
};

export function eventCategory(ev: Event): EventCategory {
	const c = ev.change;
	if (c.type === "action") {
		// What was done by another player counts as what was done.
		const a = c.action.type === "perPlayer" ? c.action.action : c.action;
		return ACTION_CATEGORIES[a.type];
	}
	if (c.type === "restore" && c.undone === null) return "end";
	return CHANGE_CATEGORIES[c.type] ?? "other";
}
