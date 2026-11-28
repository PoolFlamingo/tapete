import { useCallback, useRef, useState } from "react";
import { useLibrary } from "@/features/library/store";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { lendDeck, type ReturnDeck } from "@/stores/deck-store";

/** Cómo va la bajada de las imágenes que faltan tras recibir «solo originales». */
export type ImageDownloadProgress = {
	deckId: string;
	hechas: number;
	total: number;
	/** Los decks que quedan por hacer, este incluido. */
	quedan: number;
};

/**
 * **Bajar las imágenes que le faltan a los decks recibidos** como «solo cartas
 * originales» (Rust: `transfer_complete`, un trabajo con progreso). Un deck
 * detrás de otro; el que ya se ha pedido no se vuelve a pedir.
 */
export function useImageDownload() {
	const [progressValue, setProgressValue] = useState<ImageDownloadProgress | null>(null);
	const [failedCount, setFailedCount] = useState(0);
	const requestedIds = useRef(new Set<string>());
	const queue = useRef<Promise<void>>(Promise.resolve());
	const pending = useRef(0);

	const fetchNow = useCallback((deckIds: string[]) => {
		for (const deckId of deckIds) {
			if (requestedIds.current.has(deckId)) continue;
			requestedIds.current.add(deckId);
			pending.current += 1;
			queue.current = queue.current.then(async () => {
				// Si es el deck abierto, Rust lo va guardando: la pantalla no lo
				// pisa y al acabar mezcla lo bajado con lo que se cambió entretanto.
				let giveBack: ReturnDeck | null = null;
				try {
					giveBack = await lendDeck(deckId, { conservar: true });
					const job = await runJob(
						"pasar://imagenes-progress",
						"pasar://imagenes-done",
						() => call("transfer_complete", { deckId }),
						(p) =>
							setProgressValue({
								deckId,
								hechas: p.hechas,
								total: p.total,
								quedan: pending.current,
							}),
					);
					const finished = await job.fin;
					setFailedCount((n) => n + finished.fallidas);
				} catch {
					setFailedCount((n) => n + 1);
				} finally {
					await giveBack?.();
					pending.current -= 1;
					if (pending.current <= 0) setProgressValue(null);
					void useLibrary.getState().refrescar();
				}
			});
		}
	}, []);

	return { avance: progressValue, fallidas: failedCount, pedir: fetchNow };
}
