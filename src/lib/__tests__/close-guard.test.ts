import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/ipc", () => ({ call: vi.fn(), on: vi.fn() }));

import { hasPendingWork, pendingItems } from "@/lib/close-guard";
import { registerDialog } from "@/lib/open-dialogs";
import { useEditing } from "@/stores/editing-store";
import { useJob } from "@/stores/job-store";
import { useUpdate } from "@/stores/update-store";

afterEach(() => {
	useJob.getState().finish();
	useEditing.getState().set(null);
	useUpdate.setState({ step: "inactiva" });
});

describe("pending work when closing the app", () => {
	it("with nothing running or unsaved, it closes without asking", () => {
		const p = pendingItems();
		expect(p).toEqual({
			job: null,
			updating: false,
			dialogInProgress: false,
			dialogUnsaved: false,
			edition: false,
			deck: false,
			game: false,
		});
		expect(hasPendingWork(p)).toBe(false);
	});

	it("a long job in progress asks, with its phase (also without text)", () => {
		useJob.getState().start("exportar", "Preparando imágenes…");
		expect(pendingItems().job).toBe("Preparando imágenes…");
		expect(hasPendingWork(pendingItems())).toBe(true);
		useJob.getState().finish();
		useJob.getState().start("resolver", "");
		expect(hasPendingWork(pendingItems())).toBe(true);
	});

	it("the unsaved card being designed asks, and saving stops counting it", () => {
		useEditing.getState().set({ save: async () => true });
		expect(pendingItems().edition).toBe(true);
		expect(hasPendingWork(pendingItems())).toBe(true);
		useEditing.getState().set(null);
		expect(pendingItems().edition).toBe(false);
	});

	it("an update downloading or installing asks; checking or having it ready, does not", () => {
		for (const step of ["bajando", "instalando"] as const) {
			useUpdate.setState({ step: step });
			expect(pendingItems().updating).toBe(true);
		}
		for (const step of ["inactiva", "buscando", "al-dia", "disponible", "lista"] as const) {
			useUpdate.setState({ step: step });
			expect(pendingItems().updating).toBe(false);
		}
	});

	it("open dialogs say whether they have a process or something unsaved", () => {
		let state = { inProgress: false, unsaved: false };
		const remove = registerDialog(() => state);
		expect(hasPendingWork(pendingItems())).toBe(false);
		state = { inProgress: true, unsaved: false };
		expect(pendingItems()).toMatchObject({ dialogInProgress: true, dialogUnsaved: false });
		state = { inProgress: false, unsaved: true };
		expect(pendingItems()).toMatchObject({ dialogInProgress: false, dialogUnsaved: true });
		// A dialog that closes no longer counts.
		remove();
		expect(hasPendingWork(pendingItems())).toBe(false);
	});

	it("several dialogs add up: it is enough for one to say so", () => {
		const removeA = registerDialog(() => ({ inProgress: false, unsaved: false }));
		const removeB = registerDialog(() => ({ inProgress: true, unsaved: false }));
		expect(pendingItems().dialogInProgress).toBe(true);
		removeB();
		expect(pendingItems().dialogInProgress).toBe(false);
		removeA();
	});

	it("a deck that could not be saved asks", () => {
		expect(pendingItems(true).deck).toBe(true);
		expect(hasPendingWork(pendingItems(true))).toBe(true);
		expect(hasPendingWork(pendingItems(false))).toBe(false);
	});
});
