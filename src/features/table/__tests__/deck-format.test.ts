import { describe, expect, it } from "vitest";
import type { GameList } from "@/bindings/GameList";
import { deckFormat } from "../factory-options";

const list = (commanders: string[]): GameList => ({
	id: "l",
	nombre: "Main",
	comandantes: commanders,
	cartas: [],
});

describe("factory format of a deck", () => {
	it("comes from the kind that Rust deduces", () => {
		expect(deckFormat("commander", null)).toBe("commander");
		expect(deckFormat("constructed", null)).toBe("constructed");
		expect(deckFormat("limited", [])).toBe("limited");
	});

	it("a list with a commander makes it Commander even if the cards do not say so", () => {
		expect(deckFormat("constructed", [list([]), list(["c1"])])).toBe("commander");
		expect(deckFormat("constructed", [list([])])).toBe("constructed");
	});

	it("what is chosen by hand overrides everything, including the list", () => {
		expect(deckFormat("commander", [list(["c1"])], "constructed")).toBe("constructed");
		expect(deckFormat("constructed", null, "commander")).toBe("commander");
		expect(deckFormat("commander", null, "limited")).toBe("limited");
	});
});
