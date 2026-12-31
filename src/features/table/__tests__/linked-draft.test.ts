import { describe, expect, it } from "vitest";
import type { Amount } from "@/bindings/Amount";
import type { EffectOffer } from "@/bindings/EffectOffer";
import type { Gives } from "@/bindings/Gives";
import type { LinkedEffect } from "@/bindings/LinkedEffect";
import type { OfferDoes } from "@/bindings/OfferDoes";
import {
	type Draft,
	draftOf,
	draftOfEffect,
	durationsFor,
	effectOfDraft,
	givesOf,
	isIncomplete,
	newDraft,
	onlyNow,
	problemOf,
	ptOfGives,
	solved,
	withPt,
	withTrait,
	withType,
} from "../linked/draft";
import { effectOf, fixed, NO_FILTER, NOTHING, sameFilter, withRange } from "../linked/logic";
import { filterText } from "../linked/names";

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

	const inForce = (x: Partial<LinkedEffect>): LinkedEffect => ({
		id: 3,
		author: 1,
		source: 7,
		sourceFace: 0,
		sourceFaceDown: false,
		controller: 1,
		gives: { ...NOTHING, traits: ["Flying"] },
		to: { type: "group", filter: NO_FILTER, except: [5] },
		lasts: { type: "untilTurnOf", player: 1 },
		condition: null,
		paused: false,
		offer: 0,
		...x,
	});

	it("an effect in force opens as it is and only changes what is touched", () => {
		const e = inForce({});
		const d = draftOfEffect(e);
		// Who was left out stays out, and it still waits for the turn of whoever it said.
		expect(effectOfDraft(d, 7, null, 0)).toMatchObject({
			to: e.to,
			lasts: e.lasts,
			gives: e.gives,
		});
		expect(effectOfDraft({ ...d, lasts: "endOfTurn" }, 7, null, 0)?.lasts).toEqual({
			type: "endOfTurn",
		});
		const some = inForce({ to: { type: "cards", cards: [4, 5] } });
		expect(draftOfEffect(some).to).toBe("kept");
		expect(effectOfDraft(draftOfEffect(some), 7, null, 0)?.to).toEqual(some.to);
		// The end of an effect whose card is gone cannot depend on it.
		expect(durationsFor(d, true, false)).not.toContain("whileSource");
	});

	it("says what is missing, and moves an ability asked for where it was meant to be given", () => {
		expect(problemOf(newDraft(false))).toEqual({ type: "nothing" });
		expect(problemOf(giving({}))).toBeNull();
		const keyword = "Can't be blocked";
		const asked = { ...newDraft(false), filter: { ...NO_FILTER, keyword, maxPower: 1 } };
		const p = problemOf(asked);
		expect(p).toEqual({ type: "asked", keyword });
		if (p?.type !== "asked") return;
		const good = solved(asked, p);
		expect([good.gives.traits, good.filter.keyword, good.filter.maxPower]).toEqual([
			[keyword],
			null,
			1,
		]);
		expect(problemOf(good)).toBeNull();
		const circular = { ...good, filter: asked.filter };
		expect(problemOf(circular)).toEqual({ type: "circular", keyword });
		// «Creatures with defender can attack»: asking for one ability to give another is right.
		expect(problemOf({ ...good, filter: { ...NO_FILTER, keyword: "Defender" } })).toBeNull();
	});

	it("power or toughness: one is enough, as the cards say it", () => {
		const t = (s: string, v?: Record<string, string | number>) =>
			s.replace(/##.*$/, "").replace(/\{(\w+)\}/g, (_, k) => String(v?.[k]));
		const power = withRange(NO_FILTER, "power", null, 1);
		expect(power.powerOrToughness).toBe(false);
		const both = withRange(power, "toughness", null, 1);
		expect(both.powerOrToughness).toBe(true);
		expect(filterText(both, t)).toBe("Mine · power or toughness 1 or less");
		expect(filterText(withRange(both, "toughness", 2, null), t)).toBe(
			"Mine · power 1 or less or toughness 2 or more",
		);
		const strict = { ...both, powerOrToughness: false };
		expect(withRange(strict, "power", null, 2).powerOrToughness).toBe(false);
		// One that does not say what it does not ask for is the same.
		const { minToughness: _, maxToughness: __, powerOrToughness: ___, ...earlier } = NO_FILTER;
		expect(sameFilter(earlier, NO_FILTER)).toBe(true);
	});
});
