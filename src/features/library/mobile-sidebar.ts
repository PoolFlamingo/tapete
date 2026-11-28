import { create } from "zustand";

/**
 * On mobile the tag sidebar does not take up a side: it slides up from the bottom in a sheet opened
 * by the “Tags” button in the toolbar. This state joins them without the two pieces knowing each
 * other (the table one, “Play”, uses them too).
 */
export const useMobileSidebar = create<{
	isOpen: boolean;
	set: (isOpen: boolean) => void;
}>((set) => ({
	isOpen: false,
	set: (isOpen) => set({ isOpen: isOpen }),
}));
