import { create } from "zustand";

/**
 * The long job in progress (one at a time): resolving a list, exporting a PDF or completing a
 * design language. It is drawn by the left panel footer and the export button, and cancelled
 * from here.
 */
export type JobKind = "resolver" | "exportar" | "idioma" | "mesa";

export type JobState = {
	kind: JobKind;
	jobId: number | null;
	/** Already translated phase text («Looking up cards…»). */
	phase: string;
	doneCount: number;
	total: number;
};

type JobStore = {
	actual: JobState | null;
	start: (kind: JobKind, phase: string) => void;
	setId: (jobId: number) => void;
	advance: (phase: string, completed: number, total: number) => void;
	finish: () => void;
};

export const useJob = create<JobStore>((set, get) => ({
	actual: null,
	start: (kind, phase) =>
		set({ actual: { kind: kind, jobId: null, phase: phase, doneCount: 0, total: 0 } }),
	setId: (jobId) => {
		const a = get().actual;
		if (a) set({ actual: { ...a, jobId } });
	},
	advance: (phase, completed, total) => {
		const a = get().actual;
		if (a) set({ actual: { ...a, phase: phase, doneCount: completed, total } });
	},
	finish: () => set({ actual: null }),
}));
