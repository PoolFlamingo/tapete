/**
 * **Identificar por foto**: qué se está identificando y para qué. Lo comparten
 * el diálogo (escritorio y galería) y el escáner en vivo de Android: la
 * bandeja es la misma, así que se puede pasar de uno a otro sin perderla.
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

/** Para qué se identifica: consultar la carta (Buscar) o meterla en el deck. */
export type RecognizeMode =
	| { tipo: "buscar" }
	/** Como «Añadir carta»: `en` es la posición y `hueco` la casilla en blanco que se rellena. */
	| { tipo: "deck"; en?: number; hueco?: string };

interface RecognizeState {
	/** El diálogo de fotos está abierto. */
	abierto: boolean;
	/** El escáner en vivo está abierto (solo Android). */
	vivo: boolean;
	modo: RecognizeMode;
	items: RecognizedItem[];
	abrir: (mode: RecognizeMode, alive: boolean) => void;
	/** Cierra el diálogo y el escáner y vacía la bandeja. */
	cerrar: () => void;
	/** Pasa del escáner al diálogo (o al revés) sin perder la bandeja. */
	verVivo: (alive: boolean) => void;
	/** Lee unas fotos (rutas o URIs de Android), una detrás de otra. */
	leer: (photos: { ruta: string; nombre?: string }[]) => Promise<void>;
	/** Lo que reconoce el escáner en vivo. */
	recibir: (r: RecognizedCard) => void;
	elegir: (key: string, id: string) => void;
	cantidad: (key: string, n: number) => void;
	quitar: (key: string) => void;
	vaciar: () => void;
}

let nextNumber = 0;
const newKey = (prefix: string) => `${prefix}-${Date.now()}-${nextNumber++}`;

/** Las fotos van de una en una: Rust ya reparte el trabajo y así la bandeja se llena en orden. */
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
				// Si se cerró mientras tanto, no se sigue leyendo.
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
