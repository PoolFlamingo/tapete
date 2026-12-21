import type { CardId } from "@/bindings/CardId";
import type { Gives } from "@/bindings/Gives";
import type { HoldKind } from "@/bindings/HoldKind";
import type { Lasts } from "@/bindings/Lasts";
import type { NewEffect } from "@/bindings/NewEffect";
import { standaloneTranslation as t } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { useScreen } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { effectOf, isOnBattlefield, lastsFor, type Numbered } from "./logic";

/**
 * **What is done with linked effects**: the menus, the dialog and the offers call these. The ones
 * that need cards ask for them on the table (`TargetingMode` «pick»), on any board, until «Done».
 */

const me = () => actingSeat(useTable.getState()) ?? 0;
const nameOf = (id: CardId | null) =>
	(id !== null && useTable.getState().cards[id]?.origin?.name) || t("a card");

export const link = (effect: NewEffect) => perform({ type: "link", effect });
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
function pickCards(text: string, run: (cards: CardId[]) => void, not: CardId | null) {
	useScreen.getState().setMode({ kind: "pick", text, picked: [], one: false, not, run });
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
			void link({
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
export function keepTapped(source: CardId) {
	const gives: Gives = {
		power: null,
		toughness: null,
		base: null,
		traits: [],
		counters: {},
		losesAbilities: false,
		noUntap: true,
		playerEffects: [],
		players: "mine",
	};
	giveToChosen(source, gives, { type: "whileSource" });
}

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
	if (e) void link(e);
}
