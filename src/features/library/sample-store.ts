import { create } from "zustand";

/** Whether the “Sample decks” dialog is open (it is opened from the library and from Play). */
type SampleStore = {
	isOpen: boolean;
	show: () => void;
	hide: () => void;
};

export const useSampleDecks = create<SampleStore>((set) => ({
	isOpen: false,
	show: () => set({ isOpen: true }),
	hide: () => set({ isOpen: false }),
}));
