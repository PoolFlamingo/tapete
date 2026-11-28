import { create } from "zustand";

/**
 * **La carta que se está diseñando y tiene cambios sin guardar** (la vista
 * «Diseñar» la apunta y la quita). Salir de ella (cambiar de carta, de
 * pantalla o cerrar la app) pregunta, y con esto la pregunta puede ofrecer
 * «Guardar y continuar»: quien pregunta no sabe cómo se guarda, lo sabe ella.
 */
export type PendingEdit = {
	/** Guarda la carta; `false` si no se pudo (el aviso ya salió). */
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
