import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";
import { effectFor } from "./effects";

/**
 * **Who is being waited for** (screen only, from the log): the player whose turn it is, unless
 * since the last pass of the turn or the last spell someone has said they are responding
 * (`responding`), thinking (`letMeThink`) or asked everyone to wait (`wait`): then it is them.
 */
const WAITING_NOTICES = new Set(["responding", "letMeThink", "wait"]);

export function waitingFor(log: readonly Event[], active: PlayerId | null): PlayerId | null {
	for (let i = log.length - 1; i >= 0; i--) {
		const ev = log[i];
		if (!ev) continue;
		const c = ev.change;
		if (c.type === "restore") break;
		if (c.type !== "action") continue;
		const a = c.action;
		if (a.type === "passTurn" || a.type === "skipTurn") break;
		if (effectFor(ev)?.kind === "stack") break;
		if (a.type === "quickNotice" && WAITING_NOTICES.has(a.kind) && ev.actor.type === "player") {
			return ev.actor.id;
		}
	}
	return active;
}
