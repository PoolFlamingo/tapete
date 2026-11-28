import { create } from "zustand";

/**
 * **The card being designed that has unsaved changes** (the «Design» view records and removes
 * it). Leaving it (changing card or screen or closing the app) asks, and with this the question
 * can offer «Save and continue»: whoever asks does not know how to save it, the view does.
 */
export type PendingEdit = {
	/** Saves the card; `false` if it could not (the notice has already appeared). */
	guardar: () => Promise<boolean>;
};

type EditingStore = {
	pendiente: PendingEdit | null;
	poner: (p: PendingEdit | null) => void;
};

export const useEditing = create<EditingStore>((set) => ({
	pendiente: null,
	poner: (pending) => set({ pendiente: pending }),
}));
