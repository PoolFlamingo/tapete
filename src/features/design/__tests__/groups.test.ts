import { describe, expect, it } from "vitest";
import type { BeforeDesign } from "@/bindings/BeforeDesign";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import { emptySlots } from "@/lib/deck-ops";
import {
	applyToDeck,
	beforeDesignOf,
	designable,
	designIsItsImage,
	groupCards,
	neighbor,
	removeDesign,
	scryfallIdOf,
	stateOf,
	usedNumbers,
	withVariant,
} from "../groups";

const img = (c: string): FaceImage => ({
	blob: c.repeat(64),
	width: 10,
	height: 14,
	origin: "upload",
});

function makeCard(id: string, scryfallId: string | null, extra: Partial<DeckCard> = {}): DeckCard {
	const [b] = emptySlots(1);
	return {
		...b,
		id,
		source: scryfallId ? { kind: "scryfall", scryfallId } : { kind: "custom" },
		front: img("a"),
		meta: { ...b.meta, name: `carta ${id}` },
		...extra,
	};
}

function makeDesign(
	cardNumber: string,
	status: CardDesign["status"] = "draft",
	before?: BeforeDesign,
): CardDesign {
	const [b] = emptySlots(1);
	return {
		version: 1,
		status,
		style: "borderless",
		faces: [],
		before: before ?? {
			source: { kind: "scryfall", scryfallId: "x" },
			back: b.back,
			edits: b.edits,
		},
		footer: { number: cardNumber, numberManual: false },
	} as unknown as CardDesign;
}

describe("scryfallIdOf", () => {
	it("gives the Scryfall id of cards, tokens and linked custom cards", () => {
		expect(scryfallIdOf(makeCard("a", "s1"))).toBe("s1");
		expect(scryfallIdOf(makeCard("t", null, { source: { kind: "token", scryfallId: "tk" } }))).toBe(
			"tk",
		);
		expect(
			scryfallIdOf(makeCard("p", null, { source: { kind: "custom", scryfallId: "s9" } })),
		).toBe("s9");
	});

	it("unlinked custom cards and empty slots have none", () => {
		expect(scryfallIdOf(makeCard("p", null))).toBeNull();
		expect(scryfallIdOf(emptySlots(1)[0])).toBeNull();
	});
});

describe("groupCards", () => {
	it("merges copies of the same card and keeps the order of appearance", () => {
		const gs = groupCards([makeCard("a", "s1"), makeCard("b", "s2"), makeCard("c", "s1")]);
		expect(gs.map((g) => g.key)).toEqual(["s:s1", "s:s2"]);
		expect(gs[0].cards.map((c) => c.id)).toEqual(["a", "c"]);
		expect(gs[0].scryfallId).toBe("s1");
	});

	it("a linked custom card goes with the Scryfall copies of that card", () => {
		const gs = groupCards([
			makeCard("a", "s1"),
			makeCard("p", null, { source: { kind: "custom", scryfallId: "s1" } }),
		]);
		expect(gs).toHaveLength(1);
		expect(gs[0].cards.map((c) => c.id)).toEqual(["a", "p"]);
	});

	it("unlinked custom cards stay on their own, one per card", () => {
		const gs = groupCards([makeCard("p1", null), makeCard("p2", null)]);
		expect(gs.map((g) => [g.key, g.scryfallId])).toEqual([
			["c:p1", null],
			["c:p2", null],
		]);
	});

	it("blank slots do not show up; an empty deck gives no groups", () => {
		expect(groupCards(emptySlots(3))).toEqual([]);
		expect(groupCards([])).toEqual([]);
	});

	it("linked Cockatrice tokens are grouped by token and can be designed", () => {
		const kelp = { kind: "custom", external: { source: "cockatrice", id: "k1" } } as const;
		const gs = groupCards([
			makeCard("a", null, { source: kelp }),
			makeCard("b", null, { source: kelp }),
			makeCard("c", null, {
				source: { kind: "custom", external: { source: "cockatrice", id: "k2" } },
			}),
		]);
		expect(gs.map((g) => [g.key, g.scryfallId, g.linked, g.cards.length])).toEqual([
			["e:cockatrice:k1", null, true, 2],
			["e:cockatrice:k2", null, true, 1],
		]);
		expect(stateOf(gs[0])).toBe("undesigned");
	});

	it("a token and a card with the same Scryfall id go together", () => {
		const gs = groupCards([
			makeCard("a", "s1"),
			makeCard("t", null, { source: { kind: "token", scryfallId: "s1" } }),
		]);
		expect(gs).toHaveLength(1);
	});
});

describe("stateOf", () => {
	it("unlinked, no design, draft and ready", () => {
		const [loose] = groupCards([makeCard("p", null)]);
		expect(stateOf(loose)).toBe("unlinked");
		const [sin] = groupCards([makeCard("a", "s1")]);
		expect(stateOf(sin)).toBe("undesigned");
		const [draftGroup] = groupCards([makeCard("a", "s1", { design: makeDesign("0001", "draft") })]);
		expect(stateOf(draftGroup)).toBe("draft");
		const [ready] = groupCards([makeCard("a", "s1", { design: makeDesign("0001", "ready") })]);
		expect(stateOf(ready)).toBe("ready");
	});

	it("the first copy of the group wins", () => {
		const [g] = groupCards([
			makeCard("a", "s1"),
			makeCard("b", "s1", { design: makeDesign("0001", "ready") }),
		]);
		expect(stateOf(g)).toBe("undesigned");
	});

	it("a group with no cards (should not happen) does not crash", () => {
		expect(stateOf({ key: "s:x", scryfallId: "x", linked: true, cards: [] })).toBe("undesigned");
	});
});

describe("beforeDesignOf", () => {
	it("a card with no design describes itself", () => {
		const c = makeCard("a", "s1");
		expect(beforeDesignOf(c)).toEqual({
			source: c.source,
			front: c.front,
			back: c.back,
			edits: c.edits,
		});
	});

	it("without an image, `front` is left unset (not `null`)", () => {
		const c = makeCard("a", "s1", { front: null });
		expect(beforeDesignOf(c).front).toBeUndefined();
	});

	it("an already designed card keeps the original “before”, not the design", () => {
		const original = beforeDesignOf(makeCard("a", "s1", { front: img("b") }));
		const c = makeCard("a", "s1", {
			front: img("d"),
			design: makeDesign("0001", "draft", original),
		});
		expect(beforeDesignOf(c)).toBe(original);
	});
});

describe("usedNumbers", () => {
	it("collects the numbers of the designed cards, in order and with repeats", () => {
		const cs = [
			makeCard("a", "s1", { design: makeDesign("0002") }),
			makeCard("b", "s2"),
			makeCard("c", "s3", { design: makeDesign("T001") }),
			makeCard("d", "s1", { design: makeDesign("0002") }),
		];
		expect(usedNumbers(cs)).toEqual(["0002", "T001", "0002"]);
	});

	it("skips empty numbers", () => {
		expect(usedNumbers([makeCard("a", "s1", { design: makeDesign("") })])).toEqual([]);
	});
});

describe("applyToDeck", () => {
	const makeFresh = (id: string) =>
		makeCard(id, "s1", {
			front: img("e"),
			meta: { ...makeCard("x", "s1").meta, name: "diseñada" },
			design: makeDesign("0007", "ready", beforeDesignOf(makeCard(id, "s1"))),
		});

	it("“all copies”: changes the group's ones and leaves the rest as they are", () => {
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1", { locked: true, front: img("b") });
		const another = makeCard("o", "s2");
		const cs = [a, another, b];
		const [g] = groupCards(cs);
		const created = makeFresh("a");
		const r = applyToDeck(cs, g, "a", created, true);
		expect(r.map((c) => c.id)).toEqual(["a", "o", "b"]);
		expect(r[0]).toBe(created);
		expect(r[1]).toBe(another);
		// The other copy: the new design with its own id, its pinned state and its own “before”.
		expect(r[2].front).toEqual(created.front);
		expect(r[2].locked).toBe(true);
		expect(r[2].design?.footer.number).toBe("0007");
		expect(r[2].design?.before.front).toEqual(img("b"));
		expect(r[2].design?.before).not.toBe(created.design?.before);
	});

	it("“only this copy”: the other ones in the group are not touched", () => {
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1");
		const [g] = groupCards([a, b]);
		const created = makeFresh("b");
		const r = applyToDeck([a, b], g, "b", created, false);
		expect(r[0]).toBe(a);
		expect(r[1]).toBe(created);
	});

	it("an already designed copy keeps the “before” from before its first design", () => {
		const original = beforeDesignOf(makeCard("b", "s1", { front: img("c") }));
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1", {
			front: img("d"),
			design: makeDesign("0001", "draft", original),
		});
		const [g] = groupCards([a, b]);
		const r = applyToDeck([a, b], g, "a", makeFresh("a"), true);
		expect(r[1].design?.before).toBe(original);
	});

	it("if Rust returns the card without a design, the copies are left without one", () => {
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1");
		const [g] = groupCards([a, b]);
		const { design: _removed, ...withoutDesign } = makeFresh("a");
		const r = applyToDeck([a, b], g, "a", withoutDesign, true);
		expect(r[1].design).toBeUndefined();
		expect(r[1].id).toBe("b");
	});
});

describe("withVariant", () => {
	it("puts the copy right after, with the same design and marked as a variant", () => {
		const d = makeDesign("0001", "ready");
		const cs = [
			makeCard("a", "s1"),
			makeCard("b", "s2", { design: d, mark: "optional" }),
			makeCard("c", "s3"),
		];
		const out = withVariant(cs, "b", "nueva");
		expect(out.map((c) => c.id)).toEqual(["a", "b", "nueva", "c"]);
		expect(out[2].mark).toBe("variant");
		expect(out[2].design).toEqual(d);
		expect(out[2].source).toEqual(cs[1].source);
		expect(out[2].locked).toBe(false);
		// The original does not change.
		expect(out[1]).toBe(cs[1]);
	});

	it("the variant is in the same group (it is still the same Scryfall card)", () => {
		const out = withVariant([makeCard("a", "s1")], "a", "v");
		expect(groupCards(out).map((g) => g.cards.length)).toEqual([2]);
	});

	it("with an id that is not there, nothing changes", () => {
		const cs = [makeCard("a", "s1")];
		expect(withVariant(cs, "no", "v")).toEqual(cs);
	});
});

describe("removeDesign", () => {
	it("returns the given cards to how they were", () => {
		const before = makeCard("a", "s1", { front: img("b") });
		const original = beforeDesignOf(before);
		const designed = {
			...before,
			front: img("d"),
			source: { kind: "custom" as const, scryfallId: "s1" },
			design: makeDesign("0001", "ready", original),
		};
		const [r] = removeDesign([designed], new Set(["a"]));
		expect(r.design).toBeUndefined();
		expect("design" in r).toBe(false);
		expect(r.source).toEqual(before.source);
		expect(r.front).toEqual(img("b"));
		expect(r.back).toEqual(before.back);
		expect(r.edits).toEqual(before.edits);
		expect(r.id).toBe("a");
	});

	it("a card that had no image goes back to `front: null`", () => {
		const original = beforeDesignOf(makeCard("a", "s1", { front: null }));
		const c = makeCard("a", "s1", { design: makeDesign("0001", "ready", original) });
		expect(removeDesign([c], new Set(["a"]))[0].front).toBeNull();
	});

	it("does not touch the ones not in the list or those without a design", () => {
		const a = makeCard("a", "s1", { design: makeDesign("0001") });
		const b = makeCard("b", "s1");
		const r = removeDesign([a, b], new Set(["b"]));
		expect(r[0]).toBe(a);
		expect(r[1]).toBe(b);
	});
});

describe("neighbor", () => {
	const gs = groupCards([
		makeCard("a1", "A"),
		makeCard("a2", "A"),
		makeCard("b1", "B"),
		makeCard("c1", "C"),
	]);

	it("without copies it jumps card by card, from any copy, and wraps around", () => {
		expect(neighbor(gs, "a1", 1, false)).toBe("b1");
		expect(neighbor(gs, "a2", 1, false)).toBe("b1");
		expect(neighbor(gs, "c1", 1, false)).toBe("a1");
		expect(neighbor(gs, "a2", -1, false)).toBe("c1");
	});

	it("with copies it goes through each copy in deck order", () => {
		expect(neighbor(gs, "a1", 1, true)).toBe("a2");
		expect(neighbor(gs, "a2", 1, true)).toBe("b1");
		expect(neighbor(gs, "b1", -1, true)).toBe("a2");
		expect(neighbor(gs, "a1", -1, true)).toBe("c1");
	});

	it("with no starting card, the first or the last; with no cards, nothing", () => {
		expect(neighbor(gs, null, 1, true)).toBe("a1");
		expect(neighbor(gs, null, -1, true)).toBe("c1");
		expect(neighbor([], "a1", 1, true)).toBeNull();
	});
});

describe("cards written by hand", () => {
	const ownData = (name: string) =>
		({ faces: [{ name }] }) as unknown as NonNullable<DeckCard["ownData"]>;
	const own = (id: string, name: string, extra: Partial<DeckCard> = {}) =>
		makeCard(id, null, { ownData: ownData(name), ...extra });

	it("can be designed, and their copies go together by name", () => {
		const groups = groupCards([own("a", "Hanno"), makeCard("b", null), own("c", "HANNO")]);
		expect(groups.map((g) => [g.cards.map((c) => c.id), g.linked])).toEqual([
			[["a", "c"], true],
			[["b"], false],
		]);
	});

	it("linked, what counts is the link", () => {
		const c = own("a", "Hanno", { source: { kind: "custom", scryfallId: "s1" } });
		expect(designable(c)).toBe(true);
		expect(groupCards([c])[0]?.key).toBe("s:s1");
	});

	it("one made from nothing keeps its design: it has no other image", () => {
		const previous = (front?: FaceImage): BeforeDesign => ({
			source: { kind: "custom" },
			front,
			back: emptySlots(1)[0]!.back,
			edits: emptySlots(1)[0]!.edits,
		});
		const scratch = own("a", "Hanno", { design: makeDesign("1", "draft", previous()) });
		const photo = own("b", "Bala", { design: makeDesign("2", "draft", previous(img("b"))) });
		expect([scratch, photo].map(designIsItsImage)).toEqual([true, false]);
		const [a, b] = removeDesign([scratch, photo], new Set(["a", "b"]));
		expect(a?.design).toBeDefined();
		expect(b?.design).toBeUndefined();
		expect(b?.ownData).toEqual(ownData("Bala"));
	});
});
