import { describe, expect, it } from "vitest";
import { connectionLook } from "../net/connection-logic";

describe("how the connection is shown when coming back from the background", () => {
	it("lost right after coming back is shown as «coming back», not as an error", () => {
		expect(connectionLook("lost", 20_000, 5_000)).toBe("rejoining");
	});
	it("once the deadline passes it is a real error again", () => {
		expect(connectionLook("lost", 20_000, 20_000)).toBe("lost");
		expect(connectionLook("lost", 0, 5_000)).toBe("lost");
	});
	it("everything else is shown as it is", () => {
		expect(connectionLook("connected", 20_000, 5_000)).toBe("connected");
		expect(connectionLook("reconnecting", 20_000, 5_000)).toBe("reconnecting");
		expect(connectionLook("searching", 20_000, 5_000)).toBe("searching");
	});
});
