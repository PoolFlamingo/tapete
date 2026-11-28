import { type Events, on } from "@/lib/ipc";

/**
 * **Un trabajo largo de Rust** (resolver una lista, exportar un PDF): se
 * lanza, avisa del avance por un evento y termina con otro.
 *
 * 🛑 Se escucha ANTES de lanzar: un trabajo corto puede terminar antes de
 * que el `invoke` devuelva su id, y su evento final se perdería. Lo que llega
 * antes de saber el id se guarda y se reparte después.
 */
type WithJobId = { jobId: number };

export type Job<D> = {
	jobId: number;
	/** Se cumple con la carga del evento final (también si fue un error). */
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
