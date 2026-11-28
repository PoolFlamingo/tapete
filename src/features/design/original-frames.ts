import { create } from "zustand";
import type { OriginalInfo } from "@/bindings/OriginalInfo";
import { call, on } from "@/lib/ipc";

/**
 * **The “Original” frames** (the Card Conjurer image ones): whether they are downloaded and the
 * download in progress. Rust downloads them the first time they are asked for
 * (`original_download`); `version` goes up when done so that whoever lists the packs asks for them
 * again.
 */
export const ORIGINAL_ID = "original";

type State = {
	info: OriginalInfo | null;
	progreso: { hechas: number; total: number } | null;
	version: number;
	cargar: () => Promise<void>;
	/** Downloads whatever is missing. Rejects with the Rust error. */
	descargar: () => Promise<void>;
};

export const useOriginalFrames = create<State>((set, get) => ({
	info: null,
	progreso: null,
	version: 0,
	cargar: async () => {
		try {
			set({ info: await call("original_info", {}) });
		} catch {
			/* no data: treated as not downloaded */
		}
	},
	descargar: async () => {
		if (get().progreso) return;
		set({ progreso: { hechas: 0, total: get().info?.total ?? 0 } });
		const unlisten = await on("original://progress", (p) =>
			set({ progreso: { hechas: p.done, total: p.total } }),
		);
		try {
			await call("original_download", {});
			set((s) => ({ version: s.version + 1 }));
		} finally {
			unlisten();
			set({ progreso: null });
			await get().cargar();
		}
	},
}));
