import { toast } from "sonner";
import type { Action } from "@/bindings/Action";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import { standaloneTranslation as t } from "@/components/language-provider";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { type Table, useTable } from "@/stores/table-store";
import { perform, stoppedByPause } from "../actions";
import { askNumber } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { LOYALTY, loyaltyOf } from "./logic";

/**
 * **«Empower Jace N»**: N loyalty counters on a Jace token of whoever does it, which is created first
 * if there is none. For the engine they are two plays it already has: a counter or a token that
 * enters with that loyalty.
 */

/** The Jace token the counters go to: with several, the one with the most loyalty. */
export function jaceOf(cards: Table["cards"], me: PlayerId): CardView | null {
	const mine = Object.values(cards).filter((c): c is CardView => {
		if (!c?.isToken || c.controller !== me || c.faceDown || c.phasedOut) return false;
		if (c.zone.type !== "owned" || c.zone.zone !== "battlefield") return false;
		const kinds = (c.origin?.info.kind ?? "").split(" // ");
		const kind = kinds[c.face] ?? kinds[0] ?? "";
		return kind.includes("Planeswalker") && /\bJace\b/.test(kind);
	});
	return mine.reduce<CardView | null>(
		(best, c) => (best === null || loyaltyOf(c) > loyaltyOf(best) ? c : best),
		null,
	);
}

/** The play of «empower Jace `n`» now. */
export async function empowerAction(n: number, me: PlayerId): Promise<Action> {
	const jace = jaceOf(useTable.getState().cards, me);
	if (jace) return { type: "counter", cards: [jace.id], kind: LOYALTY, delta: n };
	const from = await call("table_jace_for", { player: me, loyalty: n });
	return { type: "createToken", from, amount: 1, pile: false, pos: null };
}

/** The token reaches the screen a moment after the play is accepted. */
const ARRIVES_MS = 3_000;

function untilThereIsOne(me: PlayerId): Promise<void> {
	return new Promise((done) => {
		if (jaceOf(useTable.getState().cards, me)) return done();
		const end = () => {
			stop();
			window.clearTimeout(late);
			done();
		};
		const stop = useTable.subscribe((s) => jaceOf(s.cards, me) && end());
		const late = window.setTimeout(end, ARRIVES_MS);
	});
}

async function once(n: number) {
	const me = actingSeat(useTable.getState());
	if (me === null || n <= 0 || stoppedByPause()) return;
	const notice = window.setTimeout(
		() => toast.loading(t("Looking for the token…"), { id: "empower-jace" }),
		400,
	);
	try {
		const a = await empowerAction(n, me);
		if ((await perform(a)) && a.type === "createToken") await untilThereIsOne(me);
	} catch (e) {
		toast.error(errorMessage(e, t));
	} finally {
		window.clearTimeout(notice);
		toast.dismiss("empower-jace");
	}
}

/** One after another: two at once («Apply all») would create a Jace each. */
let turn: Promise<void> = Promise.resolve();

/** Empowers Jace; without `n` it is an X that the player counts. */
export function empower(n: number | null) {
	const go = (many: number) => {
		turn = turn.then(() => once(many));
	};
	if (n === null) askNumber(t("How much is X?"), 1, go);
	else go(n);
}
