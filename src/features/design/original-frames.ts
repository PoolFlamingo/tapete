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
	progress: { doneCount: number; total: number } | null;
	version: number;
	load: () => Promise<void>;
	/** Downloads whatever is missing. Rejects with the Rust error. */
	download: () => Promise<void>;
};

export const useOriginalFrames = create<State>((set, get) => ({
	info: null,
	progress: null,
	version: 0,
	load: async () => {
		try {
			set({ info: await call("original_info", {}) });
		} catch {
			/* no data: treated as not downloaded */
		}
	},
	download: async () => {
		if (get().progress) return;
		set({ progress: { doneCount: 0, total: get().info?.total ?? 0 } });
		const unlisten = await on("original://progress", (p) =>
			set({ progress: { doneCount: p.done, total: p.total } }),
		);
		try {
			await call("original_download", {});
			set((s) => ({ version: s.version + 1 }));
		} finally {
			unlisten();
			set({ progress: null });
			await get().load();
		}
	},
}));
