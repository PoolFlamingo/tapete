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

describe("pendientes al cerrar la app", () => {
	it("sin nada en marcha ni sin guardar, se cierra sin preguntar", () => {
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

	it("un trabajo largo en marcha pregunta, con su fase (también sin texto)", () => {
		useJob.getState().empezar("exportar", "Preparando imágenes…");
		expect(pendingItems().trabajo).toBe("Preparando imágenes…");
		expect(hasPendingWork(pendingItems())).toBe(true);
		useJob.getState().terminar();
		useJob.getState().empezar("resolver", "");
		expect(hasPendingWork(pendingItems())).toBe(true);
	});

	it("la carta que se diseña sin guardar pregunta, y guardar la deja de contar", () => {
		useEditing.getState().poner({ guardar: async () => true });
		expect(pendingItems().edicion).toBe(true);
		expect(hasPendingWork(pendingItems())).toBe(true);
		useEditing.getState().poner(null);
		expect(pendingItems().edicion).toBe(false);
	});

	it("una actualización bajando o instalando pregunta; buscar o tenerla lista, no", () => {
		for (const step of ["bajando", "instalando"] as const) {
			useUpdate.setState({ paso: step });
			expect(pendingItems().actualizando).toBe(true);
		}
		for (const step of ["inactiva", "buscando", "al-dia", "disponible", "lista"] as const) {
			useUpdate.setState({ paso: step });
			expect(pendingItems().actualizando).toBe(false);
		}
	});

	it("los diálogos abiertos dicen si tienen un proceso o algo sin guardar", () => {
		let state = { enCurso: false, sinGuardar: false };
		const remove = registerDialog(() => state);
		expect(hasPendingWork(pendingItems())).toBe(false);
		state = { enCurso: true, sinGuardar: false };
		expect(pendingItems()).toMatchObject({ dialogoEnCurso: true, dialogoSinGuardar: false });
		state = { enCurso: false, sinGuardar: true };
		expect(pendingItems()).toMatchObject({ dialogoEnCurso: false, dialogoSinGuardar: true });
		// Un diálogo que se cierra ya no cuenta.
		remove();
		expect(hasPendingWork(pendingItems())).toBe(false);
	});

	it("varios diálogos se juntan: basta con que uno lo diga", () => {
		const removeA = registerDialog(() => ({ enCurso: false, sinGuardar: false }));
		const removeB = registerDialog(() => ({ enCurso: true, sinGuardar: false }));
		expect(pendingItems().dialogoEnCurso).toBe(true);
		removeB();
		expect(pendingItems().dialogoEnCurso).toBe(false);
		removeA();
	});

	it("un deck que no se pudo guardar pregunta", () => {
		expect(pendingItems(true).deck).toBe(true);
		expect(hasPendingWork(pendingItems(true))).toBe(true);
		expect(hasPendingWork(pendingItems(false))).toBe(false);
	});
});
