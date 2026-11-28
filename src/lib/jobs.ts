import { type Events, on } from "@/lib/ipc";

/**
 * **A long Rust job** (resolving a list, exporting a PDF): it is launched, reports progress
 * through one event and finishes with another.
 *
 * 🛑 Listen BEFORE launching: a short job may finish before `invoke` returns its id, and its
 * final event would be lost. What arrives before the id is known is stored and dispatched
 * later.
 */
type WithJobId = { jobId: number };

export type Job<D> = {
	jobId: number;
	/** Resolves with the final event's payload (also if it was an error). */
	fin: Promise<D>;
};

export async function runJob<P extends keyof Events, D extends keyof Events>(
	progress: P,
	final: D,
	runSearch: () => Promise<number>,
	onProgress: (p: Events[P]) => void,
): Promise<Job<Events[D]>> {
	let id: number | null = null;
	const pendingProgress: Events[P][] = [];
	const pendingDone: Events[D][] = [];
	let resolve: (d: Events[D]) => void = () => {};
	const finished = new Promise<Events[D]>((r) => {
		resolve = r;
	});

	const unlistenProgress = await on(progress, (p) => {
		if (id === null) pendingProgress.push(p);
		else if ((p as WithJobId).jobId === id) onProgress(p);
	});
	const unlistenDone = await on(final, (d) => {
		if (id === null) pendingDone.push(d);
		else if ((d as WithJobId).jobId === id) settle(d);
	});
	const settle = (d: Events[D]) => {
		unlistenProgress();
		unlistenDone();
		resolve(d);
	};

	try {
		id = await runSearch();
	} catch (e) {
		unlistenProgress();
		unlistenDone();
		throw e;
	}
	const mine = id;
	for (const p of pendingProgress) if ((p as WithJobId).jobId === mine) onProgress(p);
	const d = pendingDone.find((x) => (x as WithJobId).jobId === mine);
	if (d) settle(d);
	return { jobId: mine, fin: finished };
}
