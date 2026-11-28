import { describe, expect, it } from "vitest";
import { connectionLook } from "../net/connection-logic";

describe("how the connection is shown when coming back from the background", () => {
	it("lost right after coming back is shown as «coming back», not as an error", () => {
		expect(connectionLook("perdida", 20_000, 5_000)).toBe("volviendo");
	});
	it("once the deadline passes it is a real error again", () => {
		expect(connectionLook("perdida", 20_000, 20_000)).toBe("perdida");
		expect(connectionLook("perdida", 0, 5_000)).toBe("perdida");
	});
	it("everything else is shown as it is", () => {
		expect(connectionLook("conectada", 20_000, 5_000)).toBe("conectada");
		expect(connectionLook("reconectando", 20_000, 5_000)).toBe("reconectando");
		expect(connectionLook("buscando", 20_000, 5_000)).toBe("buscando");
	});
});
