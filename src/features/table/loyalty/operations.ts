import { toast } from "sonner";
import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { LoyaltyStep } from "@/bindings/LoyaltyStep";
import type { NewEffect } from "@/bindings/NewEffect";
import type { PlayerId } from "@/bindings/PlayerId";
import { standaloneTranslation as t } from "@/components/language-provider";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { useTable } from "@/stores/table-store";
import { actionTargets, perform, stoppedByPause } from "../actions";
import { effectOf, NO_FILTER, NOTHING } from "../linked/logic";
import { reachOf } from "../linked/operations";
import { lookAt } from "../operations";
import { askNumber } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { empowerAction } from "./empower";
import { LOYALTY, loyaltyTargets, type Usable } from "./logic";

/** Raises or lowers the loyalty by hand (a counter): as many times as wanted, in any turn. */
export function changeLoyalty(id: CardId, delta: number) {
	const cards = loyaltyTargets(actionTargets(id), useTable.getState().cards, delta);
	if (cards.length === 0) return;
	return perform({ type: "counter", cards, kind: LOYALTY, delta });
}

export function setLoyalty(id: CardId) {
	const now = useTable.getState().cards[id]?.counters[LOYALTY] ?? 0;
	askNumber(t("Loyalty"), now || 1, (n) => {
		void perform({ type: "setCounter", card: id, kind: LOYALTY, value: Math.max(0, n) });
	});
}

/** The planeswalkers whose token is being looked for: a second tap does nothing meanwhile. */
const busy = new Set<CardId>();
/** From when on it is said that a token is being looked for (it is usually at hand). */
const SAY_IT_MS = 400;

/** «Each creature you control», as the engine counts it (what is animated too). */
const MY_CREATURES: NewEffect = {
	source: null,
	gives: NOTHING,
	to: { type: "group", filter: { ...NO_FILTER, types: ["Creature"] }, except: [] },
	lasts: { type: "endOfTurn" },
	condition: null,
	offer: null,
	snapshot: true,
};

/** The action of a step, or `null` if it does nothing now (no creature gets the counters). */
async function actionOf(
	s: LoyaltyStep,
	x: number,
	counted: number,
	me: PlayerId,
	{ from }: Usable,
): Promise<Action | null> {
	if (s.type === "extraTurn") return { type: "extraTurn", player: me };
	if (s.type === "offer") {
		const offer = from.origin?.info.offers?.[s.offer];
		const effect = offer && effectOf({ i: s.offer, offer }, from.id, me, null);
		return effect ? { type: "link", effect } : null;
	}
	if (s.type === "empower") {
		const many = s.n ?? counted;
		return many > 0 ? empowerAction(many, me) : null;
	}
	const n = s.n ?? x;
	if (n === 0) return null;
	switch (s.type) {
		case "token": {
			const token = await call("table_token_for", { token: s.token, player: me });
			return { type: "createToken", from: token, amount: n, pile: false, pos: null };
		}
		case "draw":
			return { type: "draw", n };
		case "mill":
			return { type: "mill", n };
		case "gainLife":
			return { type: "life", player: me, delta: n };
		case "loseLife":
			return { type: "life", player: me, delta: -n };
		case "opponentsLose":
			return { type: "lifeToAll", delta: -n, opponentsOnly: true };
		case "countersOnMine": {
			const cards = await reachOf(MY_CREATURES, me);
			return cards.length > 0 ? { type: "counter", cards, kind: "+1/+1", delta: n } : null;
		}
		// Looking at the library is a dialog, after the event.
		case "scry":
		case "surveil":
			return null;
	}
}

/** `counted`: an X that is not of the cost («where X is the number of Islands you control»). */
async function run(id: CardId, u: Usable, change: number, anyway: boolean, counted = 0) {
	const me = actingSeat(useTable.getState());
	if (me === null || busy.has(id) || stoppedByPause()) return;
	const { ability } = u;
	busy.add(id);
	const notice = window.setTimeout(
		() => toast.loading(t("Looking for the token…"), { id: "loyalty-token" }),
		SAY_IT_MS,
	);
	try {
		const does: Action[] = [];
		for (const s of ability.does) {
			const a = await actionOf(s, -change, counted, me, u);
			if (a) does.push(a);
		}
		const { text } = ability;
		const ok = await perform({ type: "loyalty", card: id, change, text, does, anyway });
		if (!ok) return;
		const last = ability.does.at(-1);
		if (last?.type === "scry" || last?.type === "surveil") {
			lookAt(last.type, "top", me, last.n ?? -change);
		}
		if (ability.byHand) toast.info(t("By hand: {what}", { what: ability.byHand }));
	} catch (e) {
		toast.error(errorMessage(e, t));
	} finally {
		window.clearTimeout(notice);
		toast.dismiss("loyalty-token");
		busy.delete(id);
	}
}

/** Uses a loyalty ability: its cost and everything the table knows how to do of it, at once. */
export function activate(id: CardId, u: Usable, anyway: boolean) {
	const { cost } = u.ability;
	if (cost !== null) {
		if (!u.ability.does.some((s) => s.type === "empower" && s.n === null))
			return void run(id, u, cost, anyway);
		askNumber(t("How much is X?"), 1, (n) => void run(id, u, cost, anyway, Math.max(0, n)));
		return;
	}
	const most = useTable.getState().cards[id]?.counters[LOYALTY] ?? 0;
	askNumber(t("How much is X?"), Math.max(1, most), (n) => void run(id, u, -Math.abs(n), anyway));
}
