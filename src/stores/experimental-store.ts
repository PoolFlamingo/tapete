import { create } from "zustand";
import { call } from "@/lib/ipc";
import { useDeck } from "./deck-store";

/**
 * **Whether the open deck is experimental** (its properties; `decks.experimental`): then its unlinked
 * cards can be written by hand and new ones made from nothing (`features/own-card/`). It is kept
 * apart from the deck, like its format: it neither marks it as changed nor is undone.
 */
const useStore = create<{ deck: string | null; on: boolean }>(() => ({ deck: null, on: false }));

/** Reads it for the open deck (when another one opens). */
function read(id: string | null) {
	useStore.setState({ deck: id, on: false });
	if (!id) return;
	call("deck_experimental_get", { id })
		.then((on) => useStore.getState().deck === id && useStore.setState({ on }))
		.catch(() => {});
}

let last: string | null = null;
function follow(id: string | null) {
	if (id === last) return;
	last = id;
	read(id);
}
useDeck.subscribe((s) => follow(s.deck?.id ?? null));
follow(useDeck.getState().deck?.id ?? null);

export const useExperimental = () => useStore((s) => s.on);

/** Whether the open deck is experimental, outside React. */
export const isExperimental = () => useStore.getState().on;

/** Marks some decks as experimental, or not; the open one finds out at once. */
export async function setExperimental(decks: string[], on: boolean) {
	await call("deck_experimental_set", { decks, experimental: on });
	const { deck } = useStore.getState();
	if (deck && decks.includes(deck)) useStore.setState({ on });
}
