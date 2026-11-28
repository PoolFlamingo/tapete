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
	| { kind: "buscar" }
	/** Like «Add card»: `en` is the position and `hueco` the blank slot being filled. */
	| { kind: "deck"; at?: number; slot?: string };

interface RecognizeState {
	/** The photo dialog is open. */
	isOpen: boolean;
	/** The live scanner is open (Android only). */
	live: boolean;
	mode: RecognizeMode;
	items: RecognizedItem[];
	open: (mode: RecognizeMode, alive: boolean) => void;
	/** Closes the dialog and the scanner and empties the tray. */
	close: () => void;
	/** Switches from the scanner to the dialog (or back) without losing the tray. */
	showLive: (alive: boolean) => void;
	/** Reads some photos (paths or Android URIs), one after another. */
	leer: (photos: { path: string; name?: string }[]) => Promise<void>;
	/** What the live scanner recognises. */
	receive: (r: RecognizedCard) => void;
	choose: (key: string, id: string) => void;
	amount: (key: string, n: number) => void;
	remove: (key: string) => void;
	empty: () => void;
}

let nextNumber = 0;
const newKey = (prefix: string) => `${prefix}-${Date.now()}-${nextNumber++}`;

/** Photos go one at a time: Rust already spreads the work and this way the tray fills in order. */
let queue: Promise<void> = Promise.resolve();

export const useRecognize = create<RecognizeState>((set, get) => ({
	isOpen: false,
	live: false,
	mode: { kind: "buscar" },
	items: [],
	open: (mode, alive) => set({ mode: mode, isOpen: !alive, live: alive, items: [] }),
	close: () => set({ isOpen: false, live: false, items: [] }),
	showLive: (alive) => set({ live: alive, isOpen: !alive }),
	leer: (photos) => {
		const keys = photos.map((f) => ({ ...f, clave: newKey("foto") }));
		set((s) => ({ items: keys.reduce((v, f) => startItem(v, f.clave, f.name), s.items) }));
		const job = queue.then(async () => {
			for (const f of keys) {
				// If it was closed meanwhile, reading does not go on.
				if (!get().items.some((i) => i.key === f.clave)) continue;
				try {
					const r = await call("recognize_photo", { path: f.path });
					if (get().items.some((i) => i.key === f.clave)) {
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
	receive: (r) => set((s) => ({ items: resolveItem(s.items, newKey("vivo"), r) })),
	choose: (key, id) => set((s) => ({ items: chooseCard(s.items, key, id) })),
	amount: (key, n) => set((s) => ({ items: changeQuantity(s.items, key, n) })),
	remove: (key) => set((s) => ({ items: removeEntries(s.items, key) })),
	empty: () => set({ items: [] }),
}));
