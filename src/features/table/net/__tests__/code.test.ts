import { describe, expect, it } from "vitest";
import { cleanDirectCode } from "../code";

describe("the pasted direct game code", () => {
	it("removes the beginning of the link and the spaces, and uppercases the prefix", () => {
		expect(cleanDirectCode(" proxybuilder://unirse/pb1-AbC dEf\n")).toBe("PB1-AbCdEf");
		expect(cleanDirectCode("tapete://unirse/pb1-AbCdEf")).toBe("PB1-AbCdEf");
		expect(cleanDirectCode("pb1-xYz")).toBe("PB1-xYz");
		expect(cleanDirectCode("PB1-xYz")).toBe("PB1-xYz");
	});

	it("accepts the web link, with or without whatever follows", () => {
		expect(cleanDirectCode("https://tapete.zodhub.app/join/PB1-AbC_d-9")).toBe("PB1-AbC_d-9");
		expect(cleanDirectCode("https://Tapete.zodhub.app/join/pb1-AbC/?utm=x#y")).toBe("PB1-AbC");
	});
});
