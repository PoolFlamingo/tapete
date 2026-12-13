import { create } from "zustand";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import { call } from "@/lib/ipc";
import { saveNow } from "@/stores/deck-store";
import { deckFormat } from "../factory-options";

/**
 * **Game lists outside the table** (Pablo, 2026-12-13): the “Game lists” section of Deck and the
 * “Game lists…” item of a deck's menu open the same editor as the table's entry, mounted once in
 * the shell (`GameListsDialogs`). `version` goes up on every save or delete so that whatever
 * shows the lists reads them again.
 */
type Store = {
	/** The deck whose lists are being looked at (the menu's dialog). */
	manager: string | null;
	/** The list being edited (`list: null`, a new one), with the format the editor checks it by. */
	editing: { deckId: string; list: GameList | null; format: Format } | null;
	version: number;
	openManager: (deckId: string) => void;
	closeManager: () => void;
	edit: (deckId: string, list: GameList | null) => Promise<void>;
	closeEditor: () => void;
	changed: () => void;
};

export const useGameLists = create<Store>((set) => ({
	manager: null,
	editing: null,
	version: 0,
	openManager: (deckId) => set({ manager: deckId }),
	closeManager: () => set({ manager: null }),
	edit: async (deckId, list) => {
		// The editor reads the deck's cards from Rust: what is pending on screen goes first.
		await saveNow();
		const format = await formatOf(deckId);
		set({ editing: { deckId, list, format } });
	},
	closeEditor: () => set({ editing: null }),
	changed: () => set((s) => ({ version: s.version + 1 })),
}));

/** The format a deck is played in, as the table's entry deduces it (`deckFormat`). */
export async function formatOf(deckId: string): Promise<Format> {
	const [details, manual, lists] = await Promise.all([
		call("deck_details", { ids: [deckId] }).catch(() => []),
		call("deck_kind_get", { id: deckId }).catch(() => null),
		call("table_lists", { deck: deckId }).catch(() => null),
	]);
	const kind = details[0]?.kind ?? manual;
	return kind ? deckFormat(kind, lists?.lists ?? null, manual) : "constructed";
}
