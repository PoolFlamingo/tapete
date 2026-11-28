import { create } from "zustand";

/**
 * Which deck transfer dialog is open. Only one at a time; `TransferDialogs` mounts it (in the app
 * frame) and it is opened by the library's “Send / Receive” button, “Share…” in a deck's menu and a
 * `.pbdeck` being imported.
 */
export type TransferDialogKind =
	| { tipo: "pasar"; pestana: "enviar" | "recibir"; ids: string[] }
	| { tipo: "compartir"; ids: string[] }
	| { tipo: "importar"; ruta: string };

type Store = {
	dialogo: TransferDialogKind | null;
	/** “Send / Receive”, with these decks already chosen (none: they are chosen inside). */
	abrirPasar: (options?: { pestana?: "enviar" | "recibir"; ids?: string[] }) => void;
	/** “Share…” of one or several decks. */
	abrirCompartir: (ids: string[]) => void;
	/** A `.pbdeck` (a path or a `content://`) that is going to be imported. */
	abrirImportar: (path: string) => void;
	cerrar: () => void;
};

export const useTransferUi = create<Store>((set) => ({
	dialogo: null,
	abrirPasar: (o) =>
		set({ dialogo: { tipo: "pasar", pestana: o?.pestana ?? "enviar", ids: o?.ids ?? [] } }),
	abrirCompartir: (ids) => set({ dialogo: { tipo: "compartir", ids } }),
	abrirImportar: (path) => set({ dialogo: { tipo: "importar", ruta: path } }),
	cerrar: () => set({ dialogo: null }),
}));
