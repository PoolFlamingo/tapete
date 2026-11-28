import { describe, expect, it } from "vitest";
import { connectionLook } from "../net/connection-logic";

describe("cómo se enseña la conexión al volver de segundo plano", () => {
	it("perdida justo tras volver se enseña como «volviendo», no como un error", () => {
		expect(connectionLook("perdida", 20_000, 5_000)).toBe("volviendo");
	});
	it("pasado el plazo vuelve a ser un error de verdad", () => {
		expect(connectionLook("perdida", 20_000, 20_000)).toBe("perdida");
		expect(connectionLook("perdida", 0, 5_000)).toBe("perdida");
	});
	it("lo demás se enseña como es", () => {
		expect(connectionLook("conectada", 20_000, 5_000)).toBe("conectada");
		expect(connectionLook("reconectando", 20_000, 5_000)).toBe("reconectando");
		expect(connectionLook("buscando", 20_000, 5_000)).toBe("buscando");
	});
});
