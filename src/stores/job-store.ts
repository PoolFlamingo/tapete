import { create } from "zustand";

/**
 * El trabajo largo en marcha (uno a la vez): resolver una lista, exportar un
 * PDF o completar un idioma de diseño. Lo pintan el pie del panel izquierdo y el botón de exportar, y desde
 * aquí se cancela.
 */
export type JobKind = "resolver" | "exportar" | "idioma" | "mesa";

export type JobState = {
	tipo: JobKind;
	jobId: number | null;
	/** Texto ya traducido de la fase («Buscando cartas…»). */
	fase: string;
	hechas: number;
	total: number;
};

type JobStore = {
	actual: JobState | null;
	empezar: (kind: JobKind, phase: string) => void;
	setId: (jobId: number) => void;
	avanzar: (phase: string, completed: number, total: number) => void;
	terminar: () => void;
};

export const useJob = create<JobStore>((set, get) => ({
	actual: null,
	empezar: (kind, phase) =>
		set({ actual: { tipo: kind, jobId: null, fase: phase, hechas: 0, total: 0 } }),
	setId: (jobId) => {
		const a = get().actual;
		if (a) set({ actual: { ...a, jobId } });
	},
	avanzar: (phase, completed, total) => {
		const a = get().actual;
		if (a) set({ actual: { ...a, fase: phase, hechas: completed, total } });
	},
	terminar: () => set({ actual: null }),
}));
