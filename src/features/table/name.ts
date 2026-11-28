import { create } from "zustand";

/**
 * **El nombre con el que se juega**: el último que se eligió. Lo comparten la
 * entrada de «Jugar» y la sala de espera de la partida en red, que lo cambia
 * en caliente (los demás lo ven al momento); se recuerda entre sesiones.
 */
const STORAGE_KEY = "proxybuilder.mesa.nombre";

/** Lo más largo que puede ser (el mismo tope que pone Rust en la sala). */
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
			/* sin almacenamiento: dura hasta cerrar la app */
		}
	},
}));
