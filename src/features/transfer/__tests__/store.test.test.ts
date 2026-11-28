import { beforeEach, describe, expect, it } from "vitest";
import { useTransferUi } from "../store";

describe("the deck transfer dialog", () => {
	beforeEach(() => useTransferUi.getState().cerrar());

	it("opens on “Send” by default, with the decks it is given", () => {
		useTransferUi.getState().abrirPasar();
		expect(useTransferUi.getState().dialogo).toEqual({ tipo: "pasar", pestana: "enviar", ids: [] });
		useTransferUi.getState().abrirPasar({ pestana: "recibir", ids: ["a"] });
		expect(useTransferUi.getState().dialogo).toEqual({
			tipo: "pasar",
			pestana: "recibir",
			ids: ["a"],
		});
	});

	it("only one is open: importing a file closes the previous one", () => {
		useTransferUi.getState().abrirCompartir(["a", "b"]);
		expect(useTransferUi.getState().dialogo?.tipo).toBe("compartir");
		useTransferUi.getState().abrirImportar("content://docs/1");
		expect(useTransferUi.getState().dialogo).toEqual({
			tipo: "importar",
			ruta: "content://docs/1",
		});
		useTransferUi.getState().cerrar();
		expect(useTransferUi.getState().dialogo).toBeNull();
	});
});
