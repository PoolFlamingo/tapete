import { create } from "zustand";

/**
 * The long job in progress (one at a time): resolving a list, exporting a PDF or completing a
 * design language. It is drawn by the left panel footer and the export button, and cancelled
 * from here.
 */
export type JobKind = "resolver" | "exportar" | "idioma" | "mesa";

export type JobState = {
	tipo: JobKind;
	jobId: number | null;
	/** Already translated phase text («Looking up cards…»). */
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
