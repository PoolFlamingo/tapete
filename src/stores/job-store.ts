import { create } from "zustand";

/**
 * The long job in progress (one at a time): resolving a list, exporting a PDF or completing a
 * design language. It is drawn by the left panel footer and the export button, and cancelled
 * from here.
 */
export type JobKind = "resolve" | "export" | "language" | "table";

export type JobState = {
	kind: JobKind;
	jobId: number | null;
	/** Already translated phase text («Looking up cards…»). */
	phase: string;
	doneCount: number;
	total: number;
};

type JobStore = {
	current: JobState | null;
	start: (kind: JobKind, phase: string) => void;
	setId: (jobId: number) => void;
	advance: (phase: string, completed: number, total: number) => void;
	finish: () => void;
};

export const useJob = create<JobStore>((set, get) => ({
	current: null,
	start: (kind, phase) =>
		set({ current: { kind: kind, jobId: null, phase: phase, doneCount: 0, total: 0 } }),
	setId: (jobId) => {
		const a = get().current;
		if (a) set({ current: { ...a, jobId } });
	},
	advance: (phase, completed, total) => {
		const a = get().current;
		if (a) set({ current: { ...a, phase: phase, doneCount: completed, total } });
	},
	finish: () => set({ current: null }),
}));
