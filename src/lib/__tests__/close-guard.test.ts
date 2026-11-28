import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/ipc", () => ({ call: vi.fn(), on: vi.fn() }));

import { hasPendingWork, pendingItems } from "@/lib/close-guard";
import { registerDialog } from "@/lib/open-dialogs";
import { useEditing } from "@/stores/editing-store";
import { useJob } from "@/stores/job-store";
import { useUpdate } from "@/stores/update-store";

afterEach(() => {
	useJob.getState().terminar();
	useEditing.getState().poner(null);
	useUpdate.setState({ paso: "inactiva" });
});

describe("pending work when closing the app", () => {
	it("with nothing running or unsaved, it closes without asking", () => {
		const p = pendingItems();
		expect(p).toEqual({
			trabajo: null,
			actualizando: false,
			dialogoEnCurso: false,
			dialogoSinGuardar: false,
			edicion: false,
			deck: false,
			partida: false,
		});
		expect(hasPendingWork(p)).toBe(false);
	});

	it("a long job in progress asks, with its phase (also without text)", () => {
		useJob.getState().empezar("exportar", "Preparando imágenes…");
		expect(pendingItems().trabajo).toBe("Preparando imágenes…");
		expect(hasPendingWork(pendingItems())).toBe(true);
		useJob.getState().terminar();
		useJob.getState().empezar("resolver", "");
		expect(hasPendingWork(pendingItems())).toBe(true);
	});

	it("the unsaved card being designed asks, and saving stops counting it", () => {
		useEditing.getState().poner({ guardar: async () => true });
		expect(pendingItems().edicion).toBe(true);
		expect(hasPendingWork(pendingItems())).toBe(true);
		useEditing.getState().poner(null);
		expect(pendingItems().edicion).toBe(false);
	});

	it("an update downloading or installing asks; checking or having it ready, does not", () => {
		for (const step of ["bajando", "instalando"] as const) {
			useUpdate.setState({ paso: step });
			expect(pendingItems().actualizando).toBe(true);
		}
		for (const step of ["inactiva", "buscando", "al-dia", "disponible", "lista"] as const) {
			useUpdate.setState({ paso: step });
			expect(pendingItems().actualizando).toBe(false);
		}
	});

	it("open dialogs say whether they have a process or something unsaved", () => {
		let state = { enCurso: false, sinGuardar: false };
		const remove = registerDialog(() => state);
		expect(hasPendingWork(pendingItems())).toBe(false);
		state = { enCurso: true, sinGuardar: false };
		expect(pendingItems()).toMatchObject({ dialogoEnCurso: true, dialogoSinGuardar: false });
		state = { enCurso: false, sinGuardar: true };
		expect(pendingItems()).toMatchObject({ dialogoEnCurso: false, dialogoSinGuardar: true });
		// A dialog that closes no longer counts.
		remove();
		expect(hasPendingWork(pendingItems())).toBe(false);
	});

	it("several dialogs add up: it is enough for one to say so", () => {
		const removeA = registerDialog(() => ({ enCurso: false, sinGuardar: false }));
		const removeB = registerDialog(() => ({ enCurso: true, sinGuardar: false }));
		expect(pendingItems().dialogoEnCurso).toBe(true);
		removeB();
		expect(pendingItems().dialogoEnCurso).toBe(false);
		removeA();
	});

	it("a deck that could not be saved asks", () => {
		expect(pendingItems(true).deck).toBe(true);
		expect(hasPendingWork(pendingItems(true))).toBe(true);
		expect(hasPendingWork(pendingItems(false))).toBe(false);
	});
});
