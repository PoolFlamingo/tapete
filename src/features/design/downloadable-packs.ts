import { create } from "zustand";
import type { DownloadablePackInfo } from "@/bindings/DownloadablePackInfo";
import { call, on } from "@/lib/ipc";

/**
 * **The downloadable frame packs** from the packs repository (Balatro): their state and the
 * download in progress. `version` goes up when a download finishes so that whoever lists the packs
 * asks for them again.
 */
type State = {
	list: DownloadablePackInfo[] | null;
	progress: { id: string; doneCount: number; total: number } | null;
	version: number;
	load: () => Promise<void>;
	/** Downloads whatever a pack is missing. Rejects with the Rust error. */
	download: (id: string) => Promise<void>;
};

export const useDownloadablePacks = create<State>((set, get) => ({
	list: null,
	progress: null,
	version: 0,
	load: async () => {
		try {
			set({ list: await call("packs_downloadable_list", {}) });
		} catch {
			set({ list: [] });
		}
	},
	download: async (id) => {
		if (get().progress) return;
		set({ progress: { id, doneCount: 0, total: 0 } });
		const unlisten = await on("packs://progress", (p) => {
			if (p.id === id) set({ progress: { id, doneCount: p.done, total: p.total } });
		});
		try {
			await call("pack_downloadable_download", { id });
			set((s) => ({ version: s.version + 1 }));
		} finally {
			unlisten();
			set({ progress: null });
			await get().load();
		}
	},
}));
