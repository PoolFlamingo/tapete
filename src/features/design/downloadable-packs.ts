import { create } from "zustand";
import type { DownloadablePackInfo } from "@/bindings/DownloadablePackInfo";
import { call, on } from "@/lib/ipc";

/**
 * **The downloadable frame packs** from the packs repository (Balatro): their state and the
 * download in progress. `version` goes up when a download finishes so that whoever lists the packs
 * asks for them again.
 */
type State = {
	lista: DownloadablePackInfo[] | null;
	progreso: { id: string; hechas: number; total: number } | null;
	version: number;
	cargar: () => Promise<void>;
	/** Downloads whatever a pack is missing. Rejects with the Rust error. */
	descargar: (id: string) => Promise<void>;
};

export const useDownloadablePacks = create<State>((set, get) => ({
	lista: null,
	progreso: null,
	version: 0,
	cargar: async () => {
		try {
			set({ lista: await call("packs_downloadable_list", {}) });
		} catch {
			set({ lista: [] });
		}
	},
	descargar: async (id) => {
		if (get().progreso) return;
		set({ progreso: { id, hechas: 0, total: 0 } });
		const unlisten = await on("packs://progress", (p) => {
			if (p.id === id) set({ progreso: { id, hechas: p.done, total: p.total } });
		});
		try {
			await call("pack_downloadable_download", { id });
			set((s) => ({ version: s.version + 1 }));
		} finally {
			unlisten();
			set({ progreso: null });
			await get().cargar();
		}
	},
}));
