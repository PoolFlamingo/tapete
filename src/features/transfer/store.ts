import { create } from "zustand";

/**
 * Which deck transfer dialog is open. Only one at a time; `TransferDialogs` mounts it (in the app
 * frame) and it is opened by the library's “Send / Receive” button, “Share…” in a deck's menu and a
 * `.tapdeck` being imported.
 */
export type TransferDialogKind =
	| { kind: "transfer"; tab: "send" | "receive"; ids: string[] }
	| { kind: "share"; ids: string[] }
	| { kind: "import"; path: string };

type Store = {
	dialog: TransferDialogKind | null;
	/** “Send / Receive”, with these decks already chosen (none: they are chosen inside). */
	openTransfer: (options?: { tab?: "send" | "receive"; ids?: string[] }) => void;
	/** “Share…” of one or several decks. */
	openShare: (ids: string[]) => void;
	/** A `.tapdeck` (a path or a `content://`) that is going to be imported. */
	openImport: (path: string) => void;
	close: () => void;
};

export const useTransferUi = create<Store>((set) => ({
	dialog: null,
	openTransfer: (o) =>
		set({ dialog: { kind: "transfer", tab: o?.tab ?? "send", ids: o?.ids ?? [] } }),
	openShare: (ids) => set({ dialog: { kind: "share", ids } }),
	openImport: (path) => set({ dialog: { kind: "import", path: path } }),
	close: () => set({ dialog: null }),
}));
