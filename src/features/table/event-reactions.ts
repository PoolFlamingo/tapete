import type { Event } from "@/bindings/Event";
import { useChat } from "@/stores/chat-store";
import { useReplay } from "@/stores/replay-store";
import { type Table, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { BUBBLE_MS, eventMessage } from "./chat-logic";
import { useDice } from "./dice/queue";
import { announceCards } from "./effects";
import { newEvents } from "./replay-logic";
import { useScreen } from "./screen";
import { eventSound, playSound } from "./sounds";

/**
 * **What the screen does when a new event arrives** (only the current ones: what
 * arrives with the whole view or in a replay does not sound or show in speech
 * bubbles): the bubble of a message and the count of unread ones, and the table
 * sounds (`sounds.ts`). Called by `connection.ts` for each patch, already
 * applied to the view.
 *
 * `effectsOnly`: the replay, where the messages are already in the log and there
 * are no bubbles or unread count, only sound.
 */
export function reactToEvent(ev: Event, effectsOnly = false) {
	const table = useTable.getState();
	const chat = useChat.getState();
	const m = eventMessage(ev);
	const sound = eventSound(ev, table.me, table.general?.turn.active ?? null);
	// Whoever is muted makes no sound either.
	if (sound && !(m && chat.muted.includes(m.player))) playSound(sound);
	if (effectsOnly || !m || chat.muted.includes(m.player)) return;
	chat.set(m.player, { seq: m.seq, text: m.text, notice: m.notice });
	window.setTimeout(() => useChat.getState().remove(m.player, m.seq), BUBBLE_MS);
	const mine = table.me === m.player;
	if (!mine && useScreen.getState().panel !== "chat") chat.addUnread();
}

/**
 * **The replay effects**: a replay receives the whole game at each point, not a
 * patch per event, so what just happened is taken from what the new view brings
 * extra in the log (`before` is the previous view's). If the step is a short one
 * forward, cards and turn sound and the dice are rolled, as in the game. A jump
 * or going back, no; and it can be turned off in Settings > Table. The cards also turn over,
 * land and leave as they did, whether or not there are sounds: that is movement, and it
 * follows «Reduce animations».
 */
export function reactInReplay(before: Table & { log: readonly Event[] }) {
	const rep = useReplay.getState();
	if (!rep.isActive || rep.animateMs === 0) return;
	const table = useTable.getState();
	const events = newEvents(before.log, table.log);
	const last = events[events.length - 1];
	if (last) {
		const ids = (cards: Table["cards"]) => Object.values(cards).map((c) => c.id);
		const removed = ids(before.cards).filter((id) => !table.cards[id]);
		announceCards(before, table, ids(table.cards), removed, last);
	}
	if (!useUi.getState().table.replayEffects) return;
	for (const ev of events) {
		reactToEvent(ev, true);
		useDice.getState().enqueue(ev);
	}
}
