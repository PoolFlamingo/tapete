import { useEffect, useState } from "react";
import { useLang } from "@/components/language-provider";
import { rebuildThumbnails } from "@/features/design/renumber";
import { openInitialDeck, startAutosave, useDeck } from "@/stores/deck-store";
import { startPlan } from "@/stores/plan-store";

/**
 * At startup: opens the last deck (or creates one), turns on autosave and the undo/redo shortcuts.
 * Returns the error if nothing could be opened.
 */
export function useInitialDeck(): unknown {
	const { t } = useLang();
	const [error, setError] = useState<unknown>(null);

	useEffect(() => {
		const stop = startAutosave();
		const stopPlan = startPlan();
		// On opening a deck, the design thumbnails that have gone stale (a collection, a font, the
		// engine… changed) are rebuilt.
		const stopDesigns = useDeck.subscribe((s, before) => {
			if (s.deck && s.deck.id !== before.deck?.id) void rebuildThumbnails();
		});
		openInitialDeck(t("Untitled deck")).catch(setError);
		return () => {
			stop();
			stopPlan();
			stopDesigns();
		};
		// Only on mount: the new deck's name is decided once.
	}, []);

	useEffect(() => {
		const onKeyDown = (e: KeyboardEvent) => {
			if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "z") return;
			// In a text field the field's own undo rules.
			const el = e.target instanceof Element ? e.target : null;
			if (el?.closest("input, textarea, [contenteditable='true']")) return;
			e.preventDefault();
			if (e.shiftKey) useDeck.getState().rehacer();
			else useDeck.getState().deshacer();
		};
		window.addEventListener("keydown", onKeyDown);
		return () => window.removeEventListener("keydown", onKeyDown);
	}, []);

	return error;
}
