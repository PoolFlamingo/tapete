import { toast } from "sonner";
import type { ArrowKind } from "@/bindings/ArrowKind";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { PlayerId } from "@/bindings/PlayerId";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { endpointOwner } from "./arrow-logic";
import { alreadyTapped, creaturesOf, toTapOnAttack } from "./combat-logic";
import { endpointOf, seatOfEndpoint } from "./ghosts/logic";
import { isOnBattlefield } from "./linked/logic";
import * as op from "./operations";
import { attackersOf, isAttackable } from "./pile-attack";
import { type TargetingMode, useScreen } from "./screen";
import { shouldEnterCombat } from "./steps";
import { attacksTeammate } from "./teams";

type Translate = (text: string, vars?: Record<string, string | number>) => string;

/** What the browser takes to send the `click` of a tap, at most. */
const CLICK_MS = 80;

/** Warns if an attack goes against a teammate and friendly fire is off. */
function warnFriendlyFire(
	from: CardView | undefined,
	against: PlayerId,
	t: Translate,
	mode: { arrow: ArrowKind },
) {
	const m = useTable.getState();
	if (mode.arrow !== "attack" || !from) return;
	if (attacksTeammate(m.players, m.variants, from.controller, against)) {
		toast.warning(t("That player is on your team and friendly fire is off."));
	}
}

/**
 * An arrow to `a` from the mode's card and, "together", from the other chosen
 * ones (except any that is the target itself). The engine only knows single
 * arrows: they go one after another, in order.
 */
async function addArrows(
	mode: Extract<TargetingMode, { kind: "arrow" }>,
	a: Endpoint,
	t?: Translate,
) {
	// With phases on, attacking takes the marker to Combat (the attacker does not have to remember).
	if (mode.arrow === "attack" && shouldEnterCombat(useTable.getState())) {
		await op.setStep("combat");
	}
	// The combat assistance taps who attacks (not with vigilance) and warns of who already was.
	// An attack arrow to a creature is not an attack (an arrow to an attacker is a block, as it
	// was drawn before there were block arrows): it taps nothing.
	const m = useTable.getState();
	const attacks = mode.arrow === "attack" && isAttackable(a, m.cards);
	const chosen = [mode.source, ...(mode.others ?? [])];
	// A pile of cards attacks whole: each one with its arrow (one of tokens is a single card).
	const all = attacks ? chosen.flatMap((id) => attackersOf(id, m.cards)) : chosen;
	const sources = [...new Set(all)].filter((from) => !(a.type === "card" && a.id === from));
	const assisted = attacks && m.variants?.combat === true;
	const tapped = assisted ? alreadyTapped(sources, m.cards) : [];
	const toTap = assisted ? toTapOnAttack(sources, m.cards) : [];
	for (const from of sources) {
		if (
			!(await perform({ type: "arrow", from: { type: "card", id: from }, to: a, kind: mode.arrow }))
		)
			return;
	}
	if (toTap.length > 0) await perform({ type: "tap", cards: toTap, tapped: true });
	if (t) warnTapped(tapped, m.cards, t);
}

function warnTapped(
	tapped: readonly CardId[],
	cards: Record<CardId, CardView | undefined>,
	t: Translate,
) {
	if (tapped.length === 0) return;
	const names = new Set(tapped.map((id) => cards[id]?.origin?.name ?? "?"));
	toast.warning(
		t("{name} was already tapped: it probably can't attack.", { name: [...names].join(", ") }),
	);
}

/**
 * A pile attacks several targets, so many to each: one event, like any attack (the marker goes to
 * Combat, and the combat assistance taps the ones that go).
 */
export async function splitAttack(pile: CardId, parts: [Endpoint, number][], t: Translate) {
	if (parts.length === 0) return;
	if (shouldEnterCombat(useTable.getState())) await op.setStep("combat");
	const m = useTable.getState();
	const assisted = m.variants?.combat === true;
	const tap = assisted && toTapOnAttack([pile], m.cards).length > 0;
	const done = await perform({ type: "attackFromPile", pile, parts, tap });
	if (done && assisted) warnTapped(alreadyTapped([pile], m.cards), m.cards, t);
}

/** The seat of the ghost that fights and is attacked by this creature: its creatures block it. */
export function ghostDefending(
	m: Pick<ReturnType<typeof useTable.getState>, "general">,
	attacker: CardId,
): PlayerId | null {
	const f = (m.general?.arrows ?? []).find(
		(x) => x.kind === "attack" && x.from.type === "card" && x.from.id === attacker,
	);
	return f ? seatOfEndpoint(m.general, f.to) : null;
}

/** A block from each of my creatures to the attacker (the engine checks that it attacks). */
async function addBlock(blocker: CardId, attacker: CardId) {
	// Tapping the same creature twice does not draw the same block twice.
	const already = (useTable.getState().general?.arrows ?? []).some(
		(f) =>
			f.kind === "block" &&
			f.from.type === "card" &&
			f.from.id === blocker &&
			f.to.type === "card" &&
			f.to.id === attacker,
	);
	if (already) return;
	await perform({
		type: "arrow",
		from: { type: "card", id: blocker },
		to: { type: "card", id: attacker },
		kind: "block",
	});
}

/**
 * With the target-choosing mode in progress (attach, arrow), this card is the
 * chosen one: what was due is done and the mode ends. Returns `false` if there
 * is no mode (the card is clicked as usual). It works for cards of any table,
 * also the one viewed small in a local game.
 */
export function chooseCard(c: CardView, t: Translate): boolean {
	const screen = useScreen.getState();
	const mode = screen.mode;
	if (!mode) return false;
	// Choosing blockers goes on until «Done»: each creature of mine blocks the attacker.
	if (mode.kind === "block") {
		const m = useTable.getState();
		// Against a ghost, whoever plays also chooses for it.
		const me = ghostDefending(m, mode.attacker) ?? m.me;
		if (me !== null && c.id !== mode.attacker && creaturesOf([c.id], m.cards, me).length > 0) {
			void addBlock(c.id, mode.attacker);
		} else {
			toast.warning(
				t(
					me === m.me
						? "Choose one of your creatures on the battlefield to block with."
						: "Choose one of the ghost's creatures to block with.",
				),
			);
		}
		return true;
	}
	if (mode.kind === "pick") {
		if (!isOnBattlefield(c) || c.id === mode.not || mode.only?.includes(c.id) === false) {
			toast.warning(t("Choose another card of the battlefield."));
			return true;
		}
		if (mode.one) {
			screen.setMode(null);
			// After the click of this same tap: what it opens would receive it.
			window.setTimeout(() => mode.run([c.id]), CLICK_MS);
			return true;
		}
		const picked = mode.picked.includes(c.id)
			? mode.picked.filter((x) => x !== c.id)
			: [...mode.picked, c.id];
		screen.setMode({ ...mode, picked });
		return true;
	}
	screen.setMode(null);
	if (mode.kind === "note") {
		if (c.zone.type === "owned" && c.zone.zone === "battlefield") {
			void perform({ type: "attachNote", id: mode.note, card: c.id });
		} else {
			toast.warning(t("Notes can only be pinned to battlefield cards."));
		}
	} else if (mode.kind === "attach" && mode.card !== c.id) {
		void op.attach(mode.card, c.id);
	} else if (mode.kind === "arrow" && mode.source !== c.id) {
		warnFriendlyFire(useTable.getState().cards[mode.source], c.controller, t, mode);
		void addArrows(mode, { type: "card", id: c.id }, t);
	}
	return true;
}

/**
 * With an arrow in progress, the solitaire ghost is the target (its life
 * counter). Returns `false` if there is no arrow to place.
 */
export function chooseGhost(_t: Translate, other: number | null = null): boolean {
	const screen = useScreen.getState();
	const mode = screen.mode;
	if (mode?.kind !== "arrow") return false;
	screen.setMode(null);
	// Blocking is done against a creature, never against a player or ghost.
	if (mode.arrow === "block") return true;
	showGhost(other);
	void addArrows(mode, endpointOf(other));
	return true;
}

/**
 * Whether the arrow being drawn from my creature is (or may well be) a block against `player`:
 * «Block…», or «Attack / target» while `player`'s creatures attack its controller (with the combat
 * assistance).
 */
function isBlockingArrow(
	mode: Extract<TargetingMode, { kind: "arrow" }>,
	player: PlayerId,
): boolean {
	if (mode.arrow === "block") return true;
	const m = useTable.getState();
	const mine = m.cards[mode.source]?.controller;
	if (m.variants?.combat !== true || mine === undefined || mine === player) return false;
	return (m.general?.arrows ?? []).some(
		(f) =>
			f.kind === "attack" &&
			f.from.type === "card" &&
			m.cards[f.from.id]?.controller === player &&
			endpointOwner(f.to, m.cards) === mine,
	);
}

/**
 * With an arrow in progress, this player is the target (clicking their table).
 * Returns `false` if there is no arrow to place (attach only accepts cards).
 */
export function choosePlayer(player: PlayerId, t: Translate): boolean {
	const screen = useScreen.getState();
	const mode = screen.mode;
	if (mode?.kind !== "arrow") return false;
	// Blocking: the mode stays, so that on the phone (one board at a time) the seat of the
	// attacker opens their board, where the attacking creature is tapped.
	if (isBlockingArrow(mode, player)) return false;
	screen.setMode(null);
	warnFriendlyFire(useTable.getState().cards[mode.source], player, t, mode);
	void addArrows(mode, { type: "player", id: player }, t);
	return true;
}

/**
 * **The attack in one gesture**: my creatures were dropped on a player (their miniature, their
 * life or their seat). One attack arrow goes from each, as if they had been drawn by hand.
 * Returns `false` if none of the dragged cards can attack (nothing was done).
 */
export function attackPlayer(ids: readonly number[], player: PlayerId, t: Translate): boolean {
	const m = useTable.getState();
	if (m.me === null) return false;
	const attackers = creaturesOf(ids, m.cards, m.me);
	const [first, ...rest] = attackers;
	if (first === undefined || player === m.me) return false;
	const mode = { kind: "arrow", source: first, arrow: "attack", others: rest } as const;
	warnFriendlyFire(m.cards[first], player, t, mode);
	void addArrows(mode, { type: "player", id: player }, t);
	return true;
}

/** The same, dropped on a ghost: on its side of the table or on its life. */
export function attackGhost(ids: readonly number[], other: number | null): boolean {
	const m = useTable.getState();
	if (m.me === null) return false;
	const [first, ...rest] = creaturesOf(ids, m.cards, m.me);
	if (first === undefined) return false;
	showGhost(other);
	void addArrows(
		{ kind: "arrow", source: first, arrow: "attack", others: rest },
		endpointOf(other),
	);
	return true;
}

/** On a phone, which shows one ghost at a time: the one attacked, whose blocks are next. */
const showGhost = (other: number | null) => useScreen.getState().watchGhost((other ?? -1) + 1);

/** The ghost under a point, if any (`other`: its place, `null` for the first one). */
export function attackGhostAt(x: number, y: number): { other: number | null } | null {
	for (const el of document.elementsFromPoint(x, y)) {
		const v = (el as HTMLElement).dataset?.attackGhost;
		if (v !== undefined) return { other: v === "" ? null : Number(v) };
	}
	return null;
}

/**
 * **Blocking in one gesture**: my creatures were dropped on an attacker's row of the combat
 * panel (`data-block-attacker`). Each one blocks it. Returns `false` if none of the dragged
 * cards can block (nothing was done).
 */
export function blockWith(ids: readonly CardId[], attacker: CardId): boolean {
	const m = useTable.getState();
	if (m.me === null) return false;
	const blockers = creaturesOf(ids, m.cards, m.me).filter((id) => id !== attacker);
	for (const b of blockers) void addBlock(b, attacker);
	return blockers.length > 0;
}

/** The attacker whose row of the combat panel is under a point, if any. */
export function blockTargetAt(x: number, y: number): CardId | null {
	for (const el of document.elementsFromPoint(x, y)) {
		const v = (el as HTMLElement).dataset?.blockAttacker;
		if (v !== undefined && v !== "" && Number.isFinite(Number(v))) return Number(v);
	}
	return null;
}

/** The player under a point that is the target of an attack (a miniature, a life, a seat), if any. */
export function attackTargetAt(x: number, y: number): PlayerId | null {
	for (const el of document.elementsFromPoint(x, y)) {
		const v = (el as HTMLElement).dataset?.attackPlayer ?? (el as HTMLElement).dataset?.lifeOf;
		if (v !== undefined && v !== "" && Number.isFinite(Number(v))) return Number(v);
	}
	return null;
}
