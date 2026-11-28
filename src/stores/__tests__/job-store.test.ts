import { beforeEach, describe, expect, it } from "vitest";
import { useJob } from "@/stores/job-store";

describe("running job store", () => {
	beforeEach(() => useJob.getState().terminar());

	it("starts without an id and at zero", () => {
		useJob.getState().empezar("resolver", "Buscando cartas…");
		expect(useJob.getState().actual).toEqual({
			tipo: "resolver",
			jobId: null,
			fase: "Buscando cartas…",
			hechas: 0,
			total: 0,
		});
	});

	it("stores the id and progress without losing the rest", () => {
		const s = useJob.getState;
		s().empezar("exportar", "Preparando");
		s().setId(42);
		s().avanzar("Pintando", 3, 10);
		expect(s().actual).toEqual({
			tipo: "exportar",
			jobId: 42,
			fase: "Pintando",
			hechas: 3,
			total: 10,
		});
		s().terminar();
		expect(s().actual).toBeNull();
	});

	it("without a job, the id and progress do not create one", () => {
		useJob.getState().setId(1);
		useJob.getState().avanzar("x", 1, 2);
		expect(useJob.getState().actual).toBeNull();
	});

	it("starting another job replaces the previous one", () => {
		const s = useJob.getState;
		s().empezar("resolver", "a");
		s().setId(5);
		s().empezar("exportar", "b");
		expect(s().actual?.jobId).toBeNull();
		expect(s().actual?.tipo).toBe("exportar");
	});
});
