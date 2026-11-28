import { useCallback, useRef, useState } from "react";
import { useLibrary } from "@/features/library/store";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { lendDeck, type ReturnDeck } from "@/stores/deck-store";

/** How the download of the missing images is going after receiving “originals only”. */
export type ImageDownloadProgress = {
	deckId: string;
	hechas: number;
	total: number;
	/** The decks left to do, this one included. */
	quedan: number;
};

/**
 * **Download the missing images of the decks received** as “original cards only” (Rust:
 * `transfer_complete`, a job with progress). One deck after another; one already requested is not
 * requested again.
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
				// If it is the open deck, Rust keeps saving it: the screen does not overwrite it, and at
				// the end it merges what was downloaded with what changed in the meantime.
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
