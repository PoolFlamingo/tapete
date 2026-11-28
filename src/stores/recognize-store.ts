/**
 * **Identify by photo**: what is being identified and what for. Shared by the dialog (desktop
 * and gallery) and the Android live scanner: the tray is the same one, so you can switch from
 * one to the other without losing it.
 */
import { create } from "zustand";
import type { RecognizedCard } from "@/bindings/RecognizedCard";
import {
	changeQuantity,
	chooseCard,
	failItem,
	type RecognizedItem,
	removeEntries,
	resolveItem,
	startItem,
} from "@/features/recognize/logic";
import { call } from "@/lib/ipc";

/** What the identification is for: looking up the card (Search) or putting it in the deck. */
export type RecognizeMode =
	| { tipo: "buscar" }
	/** Like «Add card»: `en` is the position and `hueco` the blank slot being filled. */
	| { tipo: "deck"; en?: number; hueco?: string };

interface RecognizeState {
	/** The photo dialog is open. */
	abierto: boolean;
	/** The live scanner is open (Android only). */
	vivo: boolean;
	modo: RecognizeMode;
	items: RecognizedItem[];
	abrir: (mode: RecognizeMode, alive: boolean) => void;
	/** Closes the dialog and the scanner and empties the tray. */
	cerrar: () => void;
	/** Switches from the scanner to the dialog (or back) without losing the tray. */
	verVivo: (alive: boolean) => void;
	/** Reads some photos (paths or Android URIs), one after another. */
	leer: (photos: { ruta: string; nombre?: string }[]) => Promise<void>;
	/** What the live scanner recognises. */
	recibir: (r: RecognizedCard) => void;
	elegir: (key: string, id: string) => void;
	cantidad: (key: string, n: number) => void;
	quitar: (key: string) => void;
	vaciar: () => void;
}

let nextNumber = 0;
const newKey = (prefix: string) => `${prefix}-${Date.now()}-${nextNumber++}`;

/** Photos go one at a time: Rust already spreads the work and this way the tray fills in order. */
let queue: Promise<void> = Promise.resolve();

export const useRecognize = create<RecognizeState>((set, get) => ({
	abierto: false,
	vivo: false,
	modo: { tipo: "buscar" },
	items: [],
	abrir: (mode, alive) => set({ modo: mode, abierto: !alive, vivo: alive, items: [] }),
	cerrar: () => set({ abierto: false, vivo: false, items: [] }),
	verVivo: (alive) => set({ vivo: alive, abierto: !alive }),
	leer: (photos) => {
		const keys = photos.map((f) => ({ ...f, clave: newKey("foto") }));
		set((s) => ({ items: keys.reduce((v, f) => startItem(v, f.clave, f.nombre), s.items) }));
		const job = queue.then(async () => {
			for (const f of keys) {
				// If it was closed meanwhile, reading does not go on.
				if (!get().items.some((i) => i.clave === f.clave)) continue;
				try {
					const r = await call("recognize_photo", { path: f.ruta });
					if (get().items.some((i) => i.clave === f.clave)) {
						set((s) => ({ items: resolveItem(s.items, f.clave, r) }));
					}
				} catch (e) {
					set((s) => ({ items: failItem(s.items, f.clave, e) }));
				}
			}
		});
		queue = job.catch(() => {});
		return job;
	},
	recibir: (r) => set((s) => ({ items: resolveItem(s.items, newKey("vivo"), r) })),
	elegir: (key, id) => set((s) => ({ items: chooseCard(s.items, key, id) })),
	cantidad: (key, n) => set((s) => ({ items: changeQuantity(s.items, key, n) })),
	quitar: (key) => set((s) => ({ items: removeEntries(s.items, key) })),
	vaciar: () => set({ items: [] }),
}));
