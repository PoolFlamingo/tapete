import { create } from "zustand";

/**
 * On mobile the tag sidebar does not take up a side: it slides up from the bottom in a sheet opened
 * by the “Tags” button in the toolbar. This state joins them without the two pieces knowing each
 * other (the table one, “Play”, uses them too).
 */
export const useMobileSidebar = create<{
	abierto: boolean;
	poner: (isOpen: boolean) => void;
}>((set) => ({
	abierto: false,
	poner: (isOpen) => set({ abierto: isOpen }),
}));
