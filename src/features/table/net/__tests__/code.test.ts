import { describe, expect, it } from "vitest";
import { cleanDirectCode } from "../code";

describe("el código de partida directa pegado", () => {
	it("quita el principio del enlace y los espacios, y pone el prefijo en mayúsculas", () => {
		expect(cleanDirectCode(" proxybuilder://unirse/pb1-AbC dEf\n")).toBe("PB1-AbCdEf");
		expect(cleanDirectCode("tapete://unirse/pb1-AbCdEf")).toBe("PB1-AbCdEf");
		expect(cleanDirectCode("pb1-xYz")).toBe("PB1-xYz");
		expect(cleanDirectCode("PB1-xYz")).toBe("PB1-xYz");
	});

	it("acepta el enlace de la web, con o sin lo que vaya detrás", () => {
		expect(cleanDirectCode("https://tapete.zodhub.app/join/PB1-AbC_d-9")).toBe("PB1-AbC_d-9");
		expect(cleanDirectCode("https://Tapete.zodhub.app/join/pb1-AbC/?utm=x#y")).toBe("PB1-AbC");
	});
});
