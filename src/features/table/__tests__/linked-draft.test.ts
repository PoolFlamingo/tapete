import { describe, expect, it } from "vitest";
import type { Amount } from "@/bindings/Amount";
import type { EffectOffer } from "@/bindings/EffectOffer";
import type { Gives } from "@/bindings/Gives";
import type { OfferDoes } from "@/bindings/OfferDoes";
import {
	type Draft,
	draftOf,
	durationsFor,
	effectOfDraft,
	givesOf,
	isIncomplete,
	newDraft,
	onlyNow,
	ptOfGives,
	withPt,
	withTrait,
	withType,
} from "../linked/draft";
import { effectOf, fixed, NO_FILTER, NOTHING } from "../linked/logic";

const offer = (does: OfferDoes): EffectOffer => ({
	text: "",
	face: 0,
	when: "enters",
	does,
	chooseType: false,
});
const per = (each: number, plus = 0): Amount => ({
	type: "per",
	each,
	plus,
	count: { type: "cards", zone: "battlefield", filter: NO_FILTER },
});
const pt = (power: Amount | null, toughness: Amount | null): Gives => ({
	...NOTHING,
	power,
	toughness,
});
const giving = (x: Partial<Draft>): Draft => ({
	...newDraft(false),
	gives: pt(fixed(1), fixed(1)),
	...x,
});

const EFFECTS: Extract<OfferDoes, { type: "effect" }>[] = [
	{
		type: "effect",
		gives: { ...pt(fixed(1), fixed(1)), traits: ["Flying", "Toxic 2"], noUntap: true },
		to: { type: "group", filter: { ...NO_FILTER, other: true, types: ["Elf"] }, except: [] },
		lasts: { type: "whileSource" },
		condition: { type: "atLeast", n: 3, filter: NO_FILTER },
		snapshot: false,
	},
	{
		type: "effect",
		gives: { ...NOTHING, base: [fixed(4), fixed(4)], losesAbilities: true },
		to: { type: "attachedTo" },
		lasts: { type: "whileSource" },
		condition: { type: "sourceCounters", kind: "charge", n: 2 },
		snapshot: false,
	},
	{
		type: "effect",
		gives: pt(per(1), fixed(0)),
		to: { type: "source" },
		lasts: { type: "whileSource" },
		condition: { type: "myTurn" },
		snapshot: false,
	},
	{
		type: "effect",
		gives: { ...pt(fixed(2), fixed(0)), counters: { shield: 1 } },
		to: { type: "group", filter: { ...NO_FILTER, attacking: true, minPower: 2 }, except: [] },
		lasts: { type: "endOfTurn" },
		condition: null,
		snapshot: true,
	},
	{
		type: "effect",
		gives: { ...NOTHING, playerEffects: ["Double damage"], players: "all" },
		to: { type: "nobody" },
		lasts: { type: "whileSource" },
		condition: null,
		snapshot: false,
	},
];

describe("an effect written by hand", () => {
	it("everything a card's text does can be opened, and gives the same if nothing is changed", () => {
		for (const does of EFFECTS) {
			const x = { i: 0, offer: offer(does) };
			const byItself = effectOf(x, 7, 0, null);
			expect(effectOfDraft(draftOf(x.offer), 7, 9, 0)).toEqual({ ...byItself, offer: null });
		}
	});

	it("and so can what asks for cards", () => {
		const gives = { ...NOTHING, traits: ["Diving"] };
		const chosen = draftOf(offer({ type: "chosen", gives, lasts: { type: "combatDamage" } }));
		expect([chosen.to, chosen.lasts, givesOf(chosen)]).toEqual(["chosen", "combatDamage", gives]);
		const hold = draftOf(offer({ type: "hold", kind: "exile", lasts: { type: "whileSource" } }));
		expect([hold.does, hold.lasts]).toEqual(["exile", "whileSource"]);
		for (const d of [chosen, hold]) {
			expect(isIncomplete(d)).toBe(false);
			expect(effectOfDraft(d, 7, null, 0)).toBeNull();
		}
	});

	it("power and toughness read back as they were written", () => {
		for (const g of [
			pt(fixed(1), fixed(-1)),
			pt(per(1), per(1)),
			pt(per(2, 1), fixed(3)),
			{ ...NOTHING, base: [per(1), per(1, 1)] as [Amount, Amount] },
		]) {
			expect(withPt(g, ptOfGives(g))).toEqual(g);
		}
		expect(withPt(pt(fixed(1), fixed(1)), { ...ptOfGives(NOTHING) })).toEqual(NOTHING);
	});

	it("what ends card by card is only of the ones there now", () => {
		expect(onlyNow(giving({}))).toBe(false);
		expect(onlyNow(giving({ lasts: "combatDamage" }))).toBe(true);
		expect(onlyNow(giving({ lasts: "nextUntap" }))).toBe(true);
		expect(onlyNow(giving({ lasts: "nextUntap", to: "source" }))).toBe(false);
		const strong = { ...NO_FILTER, minPower: 4 };
		expect(onlyNow(giving({ filter: strong }))).toBe(true);
		expect(onlyNow(giving({ filter: strong, gives: { ...NOTHING, traits: ["Haste"] } }))).toBe(
			false,
		);
		expect(effectOfDraft(giving({ lasts: "nextUntap" }), 7, null, 0)?.snapshot).toBe(true);
	});

	it("the next untap names the card", () => {
		const d = giving({ to: "attachedTo", lasts: "nextUntap" });
		expect(effectOfDraft(d, 7, 9, 0)?.to).toEqual({ type: "cards", cards: [9] });
		expect(effectOfDraft(d, 7, null, 0)).toBeNull();
	});

	it("diving lasts until it deals combat damage, unless another duration was chosen", () => {
		expect(withTrait(newDraft(false), "Diving", true).lasts).toBe("combatDamage");
		expect(withTrait(newDraft(false), "Flying", true).lasts).toBe("whileSource");
		expect(withTrait(giving({ lasts: "endOfTurn" }), "Diving", true).lasts).toBe("endOfTurn");
	});

	it("a type is in a single list", () => {
		const f = withType(withType(NO_FILTER, "Elf", "types"), "Elf", "notTypes");
		expect([f.types, f.notTypes]).toEqual([[], ["Elf"]]);
		expect(withType(f, "Elf", null)).toEqual(NO_FILTER);
	});

	it("does not mix what is left over from another kind, and offers only its durations", () => {
		const g = { ...pt(fixed(1), fixed(1)), playerEffects: ["Double damage"] };
		expect(givesOf(giving({ gives: g })).playerEffects).toEqual([]);
		expect(givesOf(giving({ does: "players", gives: g })).power).toBeNull();
		expect(isIncomplete(newDraft(false))).toBe(true);
		expect(isIncomplete(giving({}))).toBe(false);
		expect(isIncomplete(giving({ does: "players" }))).toBe(true);
		expect(durationsFor(giving({ does: "exile" }), false)).not.toContain("combatDamage");
		expect(durationsFor(giving({}), true)).toContain("whileSourceTapped");
	});
});
