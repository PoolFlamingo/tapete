import { toast } from "sonner";
import type { CardId } from "@/bindings/CardId";
import type { Gives } from "@/bindings/Gives";
import type { HoldKind } from "@/bindings/HoldKind";
import type { Lasts } from "@/bindings/Lasts";
import type { NewEffect } from "@/bindings/NewEffect";
import type { PlayerId } from "@/bindings/PlayerId";
import { standaloneTranslation as t } from "@/components/language-provider";
import { call } from "@/lib/ipc";
import { NONE, useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { DIVING, isOnlyDiving, surfacing } from "../diving";
import { empower } from "../loyalty/empower";
import { useScreen } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { effectOf, isOnBattlefield, lastsFor, NOTHING, type Numbered } from "./logic";
import { matesOf } from "./pairs";

/**
 * **What is done with linked effects**: the menus, the dialog and the offers call these. The ones
 * that need cards ask for them on the table (`TargetingMode` «pick»), on any board, until «Done».
 */

const me = () => actingSeat(useTable.getState()) ?? 0;
const nameOf = (id: CardId | null) =>
	(id !== null && useTable.getState().cards[id]?.origin?.name) || t("a card");

export const link = (effect: NewEffect) => perform({ type: "link", effect });

/** The cards an effect would reach now: the engine says it, with its own rules. */
export const reachOf = (effect: NewEffect, player: PlayerId): Promise<CardId[]> =>
	reachNow(effect, player, null).then((x) => x ?? []);

/** The same for the dialog, which may be changing one in force; `null` if it could not be asked. */
export const reachNow = (
	effect: NewEffect,
	player: PlayerId,
	editing: number | null,
): Promise<CardId[] | null> =>
	call("table_effect_reach", { effect, player, editing }).catch(() => null);

/** Changes an effect in force. */
export const edit = (id: number, effect: NewEffect) => perform({ type: "linkEdit", id, effect });

/** Makes these cards dive or brings them to the surface. */
export async function setDiving(cards: CardId[], on: boolean) {
	if (on) return void perform({ type: "keywordCounter", cards, keyword: DIVING, value: true });
	const m = useTable.getState();
	for (const a of surfacing(cards, m.cards, m.general?.linked ?? NONE)) await perform(a);
}

/**
 * Applies an effect, offered or written by hand. One that only makes something dive is not linked
 * to anything: the cards it reaches are put in that state, the same as from their menu.
 */
export async function apply(effect: NewEffect) {
	if (effect.condition !== null || !isOnlyDiving(effect.gives, effect.lasts)) {
		return void link(effect);
	}
	const cards = effect.to.type === "cards" ? effect.to.cards : await reachOf(effect, me());
	if (cards.length === 0) return void toast.info(t("There is no card like that now."));
	return setDiving(cards, true);
}

export const unlink = (ids: number[]) => perform({ type: "unlink", ids });
export const pause = (id: number, value: boolean) => perform({ type: "linkPause", id, value });

/** Takes cards out of an effect (or puts them back) without ending it. */
export const takeOut = (id: number, cards: CardId[], back = false) =>
	perform({
		type: "linkTargets",
		id,
		add: back ? cards : [],
		remove: back ? [] : cards,
	});

export const release = (id: number, back: boolean) => perform({ type: "releaseHold", id, back });

/** Asks for battlefield cards on the table and does something with them. */
function pickCards(
	text: string,
	run: (cards: CardId[]) => void,
	not: CardId | null,
	picked: CardId[] = [],
) {
	useScreen.getState().setMode({ kind: "pick", text, picked, one: false, not, run });
}

/** Asks for the card something comes from. */
export function pickSource(run: (card: CardId) => void, not: CardId | null = null) {
	useScreen.getState().setMode({
		kind: "pick",
		text: t("Choose the card it comes from"),
		picked: [],
		one: true,
		not,
		run: ([card]) => card !== undefined && run(card),
	});
}

/** Gives something to the cards that are chosen on the table. */
export function giveToChosen(
	source: CardId | null,
	gives: Gives,
	lasts: Lasts,
	offer: number | null = null,
	rest: Partial<NewEffect> = {},
) {
	pickCards(
		t("Choose the cards that get it"),
		(cards) =>
			void apply({
				source,
				gives,
				to: { type: "cards", cards },
				lasts: lastsFor(lasts, me()),
				condition: null,
				offer,
				snapshot: false,
				...rest,
			}),
		null,
	);
}

/** Changes an effect to the cards that are chosen now, starting from the ones it has. */
export function editChosen(id: number, effect: Omit<NewEffect, "to">, had: CardId[]) {
	pickCards(
		t("Choose the cards that get it"),
		(cards) => void edit(id, { ...effect, to: { type: "cards", cards } }),
		null,
		had,
	);
}

/** Pairs two creatures (Soulbond); without the second one, it is chosen on the table. */
export function pair(card: CardId, mate: CardId | null = null) {
	const m = useTable.getState();
	const mates = matesOf(card, m.cards, m.general?.pairs, me());
	const [only] = mates;
	if (only === undefined) return void toast.info(t("You have no other unpaired creature."));
	const run = (other: CardId) => void perform({ type: "pair", card, with: other });
	if (mate !== null && mates.includes(mate)) return run(mate);
	if (mates.length === 1) return run(only);
	useScreen.getState().setMode({
		kind: "pick",
		text: t("Choose who {card} is paired with", { card: nameOf(card) }),
		picked: [],
		one: true,
		not: card,
		only: mates,
		run: ([other]) => other !== undefined && run(other),
	});
}

export const unpair = (card: CardId) => perform({ type: "unpair", card });

/** Exiles or takes control of what is chosen, for as long as it lasts. */
export function holdChosen(source: CardId | null, kind: HoldKind, lasts: Lasts) {
	pickCards(
		kind === "exile"
			? t("Choose what {card} exiles", { card: nameOf(source) })
			: t("Choose what you take control of"),
		(cards) => void hold(source, cards, kind, lasts),
		source,
	);
}

export const hold = (source: CardId | null, cards: CardId[], kind: HoldKind, lasts: Lasts) =>
	perform({ type: "holdCards", source, cards, kind, lasts: lastsFor(lasts, me()) });

/** Exiles these cards until the one that is chosen now leaves. */
export function exileUntilLeaves(cards: CardId[]) {
	pickSource((source) => void hold(source, cards, "exile", { type: "whileSource" }), cards[0]);
}

/** These cards do not untap while the source is there. */
export const keepTapped = (source: CardId) =>
	giveToChosen(source, { ...NOTHING, noUntap: true }, { type: "whileSource" });

/**
 * Applies an offer of a card's text. It asks for what is missing: the creature type («of the
 * chosen type») or the cards («target creature»). A spell that has already left the stack has no
 * source on the battlefield.
 */
export function applyOffer(card: CardId, x: Numbered, type: string | null = null) {
	const c = useTable.getState().cards[card];
	const source = isOnBattlefield(c) ? card : null;
	const d = x.offer.does;
	if (x.offer.chooseType && type === null) {
		useScreen.getState().open({ kind: "linkType", card, offer: x.i });
		return;
	}
	if (d.type === "empower") return empower(d.n);
	if (d.type === "chosen") return giveToChosen(source, d.gives, d.lasts, x.i);
	if (d.type === "hold") {
		// «You control enchanted creature»: it is already chosen.
		const on = c?.attachedTo ?? null;
		if (d.kind === "control" && on !== null && d.lasts.type === "whileSource") {
			void hold(source, [on], "control", d.lasts);
			return;
		}
		return holdChosen(source, d.kind, d.lasts);
	}
	const e = effectOf(x, source, me(), type);
	if (e) void apply(e);
}
