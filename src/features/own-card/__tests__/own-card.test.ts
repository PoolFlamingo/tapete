import { describe, expect, it } from "vitest";
import type { DeckCard } from "@/bindings/DeckCard";
import { emptySlots } from "@/lib/deck-ops";
import { copiesOf, countNames } from "../actions";
import { renameInList } from "../list-text";
import { EMPTY_FACE, EMPTY_SHEET, fill, toSend, withFace, withLayout } from "../sheet";
import { figuresOf, subtypesOf, toggleType, typesOf, withSubtypes } from "../type-line";

describe("the type line by buttons", () => {
	it("puts the words in the order of the cards and keeps the subtypes", () => {
		let line = withSubtypes("", "Merfolk Pirate");
		line = toggleType(line, "Creature");
		line = toggleType(line, "Legendary");
		expect(line).toBe("Legendary Creature — Merfolk Pirate");
		expect(typesOf(line)).toEqual(["Legendary", "Creature"]);
		expect(toggleType(line, "Legendary")).toBe("Creature — Merfolk Pirate");
	});
	it("the space being typed is not lost, and without subtypes there is no dash", () => {
		const line = withSubtypes("Creature", "Merfolk ");
		expect(subtypesOf(line)).toBe("Merfolk ");
		expect(withSubtypes(line, "")).toBe("Creature");
		expect(withSubtypes("", "")).toBe("");
	});
	it("each type has its figures", () => {
		expect(figuresOf("Legendary Creature — Merfolk")).toBe("pt");
		expect(figuresOf("Artifact — Vehicle")).toBe("pt");
		expect(figuresOf("Legendary Planeswalker — Kiora")).toBe("loyalty");
		expect(figuresOf("Battle — Siege")).toBe("defense");
		expect(figuresOf("Instant")).toBeNull();
	});
});

describe("the sheet", () => {
	const read = (f: object, s: object = {}) => ({
		...EMPTY_SHEET,
		faces: [{ ...EMPTY_FACE, ...f }],
		...s,
	});
	it("what was not read stays as it was written", () => {
		const written = read({ name: "Hanno", manaCost: "1GWU" }, { rarity: "mythic" });
		const s = fill(written, read({ name: "Captain Hanno", rules: "Vigilance" }));
		expect(s.faces[0]).toMatchObject({
			name: "Captain Hanno",
			manaCost: "1GWU",
			rules: "Vigilance",
		});
		expect(s.rarity).toBe("mythic");
	});
	it("the second face appears with its layout, and is not lost by looking at another", () => {
		let s = withLayout(read({ name: "A" }), "transform");
		s = withFace(s, 1, { name: "B" });
		const normal = withLayout(s, "normal");
		expect(toSend(normal).faces.map((f) => f.name)).toEqual(["A"]);
		expect(toSend(withLayout(normal, "modalDfc")).faces.map((f) => f.name)).toEqual(["A", "B"]);
	});
});

describe("copies and names", () => {
	const [base] = emptySlots(1);
	const card = (id: string, name: string | null, blob: string, linked = false) =>
		({
			...base,
			id,
			source: { kind: "custom", scryfallId: linked ? "s" : undefined },
			front: { blob, width: 1, height: 1, origin: "upload" },
			ownData: name ? { faces: [{ name }] } : undefined,
		}) as unknown as DeckCard;
	it("the copies are those with the same data or, without any, with the same image", () => {
		const all = [
			card("a", "Hanno", "x"),
			card("b", "hanno", "y"),
			card("c", null, "x"),
			card("d", null, "x"),
			card("e", null, "x", true),
		];
		expect(copiesOf(all, "a").map((c) => c.id)).toEqual(["a", "b"]);
		expect(copiesOf(all, "c").map((c) => c.id)).toEqual(["c", "d"]);
	});
	it("counts the names and renames only the whole line", () => {
		expect(countNames(["A", "B", "A"])).toEqual([
			{ name: "A", copies: 2 },
			{ name: "B", copies: 1 },
		]);
		expect(renameInList("Commander\n1 hanno\n2x Hanno Two\nHanno", "Hanno", "Captain Hanno")).toBe(
			"Commander\n1 Captain Hanno\n2x Hanno Two\nCaptain Hanno",
		);
	});
});
