import { create } from "zustand";

/**
 * Which deck transfer dialog is open. Only one at a time; `TransferDialogs` mounts it (in the app
 * frame) and it is opened by the library's “Send / Receive” button, “Share…” in a deck's menu and a
 * `.pbdeck` being imported.
 */
export type TransferDialogKind =
	| { kind: "pasar"; tab: "enviar" | "recibir"; ids: string[] }
	| { kind: "compartir"; ids: string[] }
	| { kind: "importar"; path: string };

type Store = {
	dialog: TransferDialogKind | null;
	/** “Send / Receive”, with these decks already chosen (none: they are chosen inside). */
	openTransfer: (options?: { tab?: "enviar" | "recibir"; ids?: string[] }) => void;
	/** “Share…” of one or several decks. */
	openShare: (ids: string[]) => void;
	/** A `.pbdeck` (a path or a `content://`) that is going to be imported. */
	openImport: (path: string) => void;
	close: () => void;
};

export const useTransferUi = create<Store>((set) => ({
	dialog: null,
	openTransfer: (o) =>
		set({ dialog: { kind: "pasar", tab: o?.tab ?? "enviar", ids: o?.ids ?? [] } }),
	openShare: (ids) => set({ dialog: { kind: "compartir", ids } }),
	openImport: (path) => set({ dialog: { kind: "importar", path: path } }),
	close: () => set({ dialog: null }),
}));
