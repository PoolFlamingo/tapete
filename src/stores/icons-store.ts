import { create } from "zustand";
import type { IconData } from "@/bindings/IconData";
import { call } from "@/lib/ipc";

/** How long to wait to batch the requests of a single render, in ms. */
const BATCH_MS = 16;

type IconsStore = {
	/** The icons that are not bundled in the app and Rust already brought (`icons_data`). */
	data: Record<string, IconData>;
	/** Requests a missing one. It can be called while rendering: it does not change state right away. */
	request: (id: string) => void;
	/** Puts in the ones that arrived by another route (the picker already has them). */
	receive: (data: Record<string, IconData>) => void;
};

const requestedIds = new Set<string>();
let queued: string[] = [];
let timer: number | null = null;

export const useIcons = create<IconsStore>((set, get) => ({
	data: {},
	request: (id) => {
		if (requestedIds.has(id) || get().data[id]) return;
		requestedIds.add(id);
		queued.push(id);
		if (timer !== null) return;
		timer = window.setTimeout(() => {
			const ids = queued;
			queued = [];
			timer = null;
			call("icons_data", { ids })
				.then((d) => get().receive(d))
				// No network or saved copy: the slot stays and it can be requested again.
				.catch(() => {
					for (const i of ids) requestedIds.delete(i);
				});
		}, BATCH_MS);
	},
	receive: (data) => set({ data: { ...get().data, ...data } }),
}));
