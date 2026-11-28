import { beforeEach, describe, expect, it } from "vitest";
import { useJob } from "@/stores/job-store";

describe("running job store", () => {
	beforeEach(() => useJob.getState().finish());

	it("starts without an id and at zero", () => {
		useJob.getState().start("resolver", "Buscando cartas…");
		expect(useJob.getState().actual).toEqual({
			kind: "resolver",
			jobId: null,
			phase: "Buscando cartas…",
			doneCount: 0,
			total: 0,
		});
	});

	it("stores the id and progress without losing the rest", () => {
		const s = useJob.getState;
		s().start("exportar", "Preparando");
		s().setId(42);
		s().advance("Pintando", 3, 10);
		expect(s().actual).toEqual({
			kind: "exportar",
			jobId: 42,
			phase: "Pintando",
			doneCount: 3,
			total: 10,
		});
		s().finish();
		expect(s().actual).toBeNull();
	});

	it("without a job, the id and progress do not create one", () => {
		useJob.getState().setId(1);
		useJob.getState().advance("x", 1, 2);
		expect(useJob.getState().actual).toBeNull();
	});

	it("starting another job replaces the previous one", () => {
		const s = useJob.getState;
		s().start("resolver", "a");
		s().setId(5);
		s().start("exportar", "b");
		expect(s().actual?.jobId).toBeNull();
		expect(s().actual?.kind).toBe("exportar");
	});
});
