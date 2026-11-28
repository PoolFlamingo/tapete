import { create } from "zustand";
import type { IconData } from "@/bindings/IconData";
import { call } from "@/lib/ipc";

/** Lo que se espera a juntar las peticiones de un mismo pintado, en ms. */
const BATCH_MS = 16;

type IconsStore = {
	/** Los iconos que no van dentro de la app y ya trajo Rust (`icons_data`). */
	datos: Record<string, IconData>;
	/** Pide uno que falta. Se puede llamar al pintar: no cambia el estado al momento. */
	pedir: (id: string) => void;
	/** Mete los que llegaron por otro camino (el selector ya los tiene). */
	recibir: (data: Record<string, IconData>) => void;
};

const requestedIds = new Set<string>();
let queued: string[] = [];
let timer: number | null = null;

export const useIcons = create<IconsStore>((set, get) => ({
	datos: {},
	pedir: (id) => {
		if (requestedIds.has(id) || get().datos[id]) return;
		requestedIds.add(id);
		queued.push(id);
		if (timer !== null) return;
		timer = window.setTimeout(() => {
			const ids = queued;
			queued = [];
			timer = null;
			call("icons_data", { ids })
				.then((d) => get().recibir(d))
				// Sin red ni copia guardada: se queda el hueco y se puede volver a pedir.
				.catch(() => {
					for (const i of ids) requestedIds.delete(i);
				});
		}, BATCH_MS);
	},
	recibir: (data) => set({ datos: { ...get().datos, ...data } }),
}));
