import { describe, expect, it } from "vitest";
import type { GameList } from "@/bindings/GameList";
import { deckFormat } from "../factory-options";

const list = (commanders: string[]): GameList => ({
	id: "l",
	nombre: "Main",
	comandantes: commanders,
	cartas: [],
});

describe("formato de fábrica de un deck", () => {
	it("sale de la clase que deduce Rust", () => {
		expect(deckFormat("commander", null)).toBe("commander");
		expect(deckFormat("constructed", null)).toBe("constructed");
		expect(deckFormat("limited", [])).toBe("limited");
	});

	it("una lista con comandante lo hace Commander aunque las cartas no lo digan", () => {
		expect(deckFormat("constructed", [list([]), list(["c1"])])).toBe("commander");
		expect(deckFormat("constructed", [list([])])).toBe("constructed");
	});

	it("lo elegido a mano manda sobre todo, también sobre la lista", () => {
		expect(deckFormat("commander", [list(["c1"])], "constructed")).toBe("constructed");
		expect(deckFormat("constructed", null, "commander")).toBe("commander");
		expect(deckFormat("commander", null, "limited")).toBe("limited");
	});
});
