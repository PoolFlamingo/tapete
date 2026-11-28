import { beforeEach, describe, expect, it } from "vitest";
import { useTransferUi } from "../store";

describe("el diálogo de pasar decks", () => {
	beforeEach(() => useTransferUi.getState().cerrar());

	it("se abre en «Enviar» por defecto, con los decks que se le den", () => {
		useTransferUi.getState().abrirPasar();
		expect(useTransferUi.getState().dialogo).toEqual({ tipo: "pasar", pestana: "enviar", ids: [] });
		useTransferUi.getState().abrirPasar({ pestana: "recibir", ids: ["a"] });
		expect(useTransferUi.getState().dialogo).toEqual({
			tipo: "pasar",
			pestana: "recibir",
			ids: ["a"],
		});
	});

	it("solo hay uno abierto: importar un fichero cierra lo anterior", () => {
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
