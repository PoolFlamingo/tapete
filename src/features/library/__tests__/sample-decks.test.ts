import { describe, expect, it } from "vitest";
import { SAMPLE_DECKS } from "../sample-decks";

/** Total number of cards in a list written as `Commander` + `Deck` sections. */
function count(list: string) {
	let total = 0;
	for (const line of list.split("\n")) {
		const m = /^(\d+) \S/.exec(line);
		if (m) total += Number(m[1]);
	}
	return total;
}

describe("sample decks", () => {
	it("are ten, four or five of one colour and the rest of two", () => {
		expect(SAMPLE_DECKS).toHaveLength(10);
		const mono = SAMPLE_DECKS.filter((d) => d.colors.length === 1);
		const two = SAMPLE_DECKS.filter((d) => d.colors.length === 2);
		expect(mono).toHaveLength(5);
		expect(two).toHaveLength(5);
	});

	it("have 100 cards each, with the commander in its own section", () => {
		for (const d of SAMPLE_DECKS) {
			expect(count(d.list), d.id).toBe(100);
			expect(d.list.startsWith(`Commander\n1 ${d.commander}\n\nDeck\n`), d.id).toBe(true);
		}
	});

	it("do not repeat a card except the basic lands", () => {
		const basics = new Set(["Plains", "Island", "Swamp", "Mountain", "Forest"]);
		for (const d of SAMPLE_DECKS) {
			const seen = new Set<string>();
			for (const line of d.list.split("\n")) {
				const m = /^(\d+) (.+)$/.exec(line);
				if (!m) continue;
				const [, n, name] = m;
				if (basics.has(name)) continue;
				expect(n, `${d.id}: ${name}`).toBe("1");
				expect(seen.has(name), `${d.id}: ${name}`).toBe(false);
				seen.add(name);
			}
		}
	});

	it("have different ids and names", () => {
		expect(new Set(SAMPLE_DECKS.map((d) => d.id)).size).toBe(10);
		expect(new Set(SAMPLE_DECKS.map((d) => d.title)).size).toBe(10);
	});
});
