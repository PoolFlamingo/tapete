import { useEffect, useState } from "react";
import { useLang } from "@/components/language-provider";
import { rebuildThumbnails } from "@/features/design/renumber";
import { openInitialDeck, startAutosave, useDeck } from "@/stores/deck-store";
import { startPlan } from "@/stores/plan-store";

/**
 * Al arrancar: abre el último deck (o crea uno), enciende el autoguardado y
 * los atajos de deshacer/rehacer. Devuelve el error si no se pudo abrir nada.
 */
export function useInitialDeck(): unknown {
	const { t } = useLang();
	const [error, setError] = useState<unknown>(null);

	useEffect(() => {
		const stop = startAutosave();
		const stopPlan = startPlan();
		// Al abrir un deck, las miniaturas de diseño que se quedaron viejas
		// (cambió una colección, una letra, el motor…) se rehacen.
		const stopDesigns = useDeck.subscribe((s, before) => {
			if (s.deck && s.deck.id !== before.deck?.id) void rebuildThumbnails();
		});
		openInitialDeck(t("Deck sin título")).catch(setError);
		return () => {
			stop();
			stopPlan();
			stopDesigns();
		};
		// Solo al montar: el nombre del deck nuevo se decide una vez.
	}, []);

	useEffect(() => {
		const onKeyDown = (e: KeyboardEvent) => {
			if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "z") return;
			// En un campo de texto manda el deshacer del propio campo.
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
