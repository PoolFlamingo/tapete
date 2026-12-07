import { create } from "zustand";
import type { Note } from "@/bindings/Note";

/**
 * **The reminders on screen** (screen only): those that have gone off and wait to be dismissed
 * by tapping, and the end-of-turn ones already shown this turn (to not stop the turn pass twice).
 * `blocking`: they were raised by «Pass turn», which waits for the person.
 */
type ReminderStore = {
	items: Note[];
	blocking: boolean;
	shown: { turn: number; ids: Set<number> };
	/** Raise reminders; `blocking` if a turn pass is waiting. */
	raise: (notes: Note[], turn: number, blocking?: boolean) => void;
	dismiss: (id: number) => void;
	clear: () => void;
};

export const useReminders = create<ReminderStore>((set, get) => ({
	items: [],
	blocking: false,
	shown: { turn: -1, ids: new Set() },
	raise: (notes, turn, blocking = false) => {
		if (notes.length === 0) return;
		const before = get();
		const ids = before.shown.turn === turn ? new Set(before.shown.ids) : new Set<number>();
		for (const n of notes) ids.add(n.id);
		const have = new Set(before.items.map((n) => n.id));
		set({
			items: [...before.items, ...notes.filter((n) => !have.has(n.id))],
			blocking: before.blocking || blocking,
			shown: { turn: turn, ids: ids },
		});
	},
	dismiss: (id) => {
		const items = get().items.filter((n) => n.id !== id);
		set({ items: items, blocking: items.length > 0 && get().blocking });
	},
	clear: () => set({ items: [], blocking: false }),
}));
