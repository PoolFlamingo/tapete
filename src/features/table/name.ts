import { create } from "zustand";

/**
 * **The name you play with**: the last one chosen. It is shared by the "Play"
 * entry and the online game's waiting room, which changes it on the fly (the
 * others see it right away); it is remembered between sessions.
 */
const STORAGE_KEY = "proxybuilder.mesa.nombre";

/** The longest it can be (the same cap Rust sets in the room). */
export const MAX_NAME_LENGTH = 24;

function read(): string {
	try {
		return localStorage.getItem(STORAGE_KEY) ?? "";
	} catch {
		return "";
	}
}

type NameStore = {
	nombre: string;
	poner: (n: string) => void;
};

export const useName = create<NameStore>((set) => ({
	nombre: read(),
	poner: (name) => {
		set({ nombre: name });
		try {
			localStorage.setItem(STORAGE_KEY, name);
		} catch {
			/* without storage: it lasts until the app closes */
		}
	},
}));
