import { describe, expect, it } from "vitest";
import type { AppliedEffect } from "@/bindings/AppliedEffect";
import type { CardInfo } from "@/bindings/CardInfo";
import type { CardView } from "@/bindings/CardView";
import type { EffectOffer } from "@/bindings/EffectOffer";
import type { LinkedView } from "@/bindings/LinkedView";
import { EMPTY_TABLE, type Table } from "@/stores/table-store";
import { mayManage } from "../linked/access";
import {
	automatic,
	countedByItself,
	effectOf,
	fixed,
	givesNothing,
	givesOfCounter,
	linkedSum,
	NO_FILTER,
	NOTHING,
	offersOf,
	subtypesInPlay,
	traitsFromOthers,
	visibleOffers,
} from "../linked/logic";
import { filterText, givesText, offerText } from "../linked/names";
import { offeredBy } from "../linked/offers";
import { ptOf } from "../pt";

const t = (s: string, v?: Record<string, string | number>) =>
	s.replace(/##.*$/, "").replace(/\{(\w+)\}/g, (_, k) => String(v?.[k] ?? `{${k}}`));

const INFO = {
	kind: "Creature — Elf Druid",
	isCreature: true,
	power: "1",
	toughness: "1",
	keywords: [],
	flatBonus: null,
} as unknown as CardInfo;

function card(id: number, zone: string, info: Partial<CardInfo> = {}, rest = {}): CardView {
	return {
		id,
		zone: zone === "stack" ? { type: "common", zone } : { type: "owned", player: 0, zone },
		owner: 0,
		controller: 0,
		origin: { name: `C${id}`, faces: [], info: { ...INFO, ...info } },
		face: 0,
		tapped: false,
		faceDown: false,
		phasedOut: false,
		counters: {},
		keywords: [],
		pt: { others: [0, 0], untilEndOfTurn: [0, 0], fixed: null },
		attachedTo: null,
		ability: null,
		...rest,
	} as unknown as CardView;
}

const applied = (rest: Partial<AppliedEffect>): AppliedEffect => ({
	effect: 1,
	source: 9,
	power: 0,
	toughness: 0,
	base: null,
	traits: [],
	counters: {},
	losesAbilities: false,
	noUntap: false,
	temporary: false,
	...rest,
});

const lord: EffectOffer = {
	text: "Other Elf creatures you control get +1/+1",
	face: 0,
	when: "enters",
	does: {
		type: "effect",
		gives: { ...NOTHING, power: fixed(1), toughness: fixed(1) },
		to: {
			type: "group",
			filter: { ...NO_FILTER, other: true, types: ["Elf", "Creature"] },
			except: [],
		},
		lasts: { type: "whileSource" },
		condition: null,
		snapshot: false,
	},
	chooseType: false,
};
const sledge: EffectOffer = {
	...lord,
	does: { ...lord.does, to: { type: "attachedTo" } } as EffectOffer["does"],
};
const pump: EffectOffer = {
	...lord,
	when: "spell",
	does: { ...lord.does, lasts: { type: "endOfTurn" }, snapshot: true } as EffectOffer["does"],
};

function table(cards: CardView[], general: Record<string, unknown> = {}): Table {
	return {
		...EMPTY_TABLE,
		me: 0,
		cards: Object.fromEntries(cards.map((c) => [c.id, c])),
		general: { linked: [], holds: [], ...general } as unknown as Table["general"],
	};
}

describe("what a card has from the linked effects", () => {
	it("adds up in the power and toughness, on the base that one sets", () => {
		const linked = [
			applied({ power: 1, toughness: 1 }),
			applied({ effect: 2, base: [4, 4] }),
			applied({ effect: 3, power: 2, temporary: true }),
		];
		expect(ptOf(card(1, "battlefield", {}, { linked: linked.slice(0, 1) }))).toEqual({
			f: 2,
			r: 2,
			changed: true,
		});
		expect(ptOf(card(1, "battlefield", {}, { linked }))).toEqual({ f: 7, r: 5, changed: true });
		// What was fixed by hand still overrides it all.
		const pt = { others: [0, 0], untilEndOfTurn: [0, 0], fixed: [0, 1] };
		expect(ptOf(card(1, "battlefield", {}, { linked, pt }))?.f).toBe(0);
	});
	it("one badge per keyword, with the clock only if all of it is for a while", () => {
		const s = linkedSum([
			applied({ traits: ["Flying"], temporary: true }),
			applied({ effect: 2, traits: ["Flying", "Haste"] }),
			applied({ effect: 3, traits: ["Trample"], temporary: true }),
		]);
		expect(s.traits).toEqual([
			{ kind: "Flying", temporary: false },
			{ kind: "Haste", temporary: false },
			{ kind: "Trample", temporary: true },
		]);
		expect(s.temporary).toBe(false);
	});
	it("a +X/+Y counter linked is power and toughness, not a counter", () => {
		expect(givesOfCounter("+1/+2", 2)).toEqual({
			...NOTHING,
			power: fixed(2),
			toughness: fixed(4),
		});
		expect(givesOfCounter("shield", 1).counters).toEqual({ shield: 1 });
		expect(givesNothing(NOTHING)).toBe(true);
	});
});

describe("what a card offers", () => {
	const hand = card(1, "hand", { offers: [lord] });
	const there = card(1, "battlefield", { offers: [lord] });
	it("when it enters, and only what is mine", () => {
		expect(offeredBy(table([hand]), table([there]), 0)).toEqual([{ card: 1, i: 0 }]);
		expect(offeredBy(table([hand]), table([there]), 1)).toEqual([]);
		// It was already there: tapping it is not entering.
		const tapped = { ...there, tapped: true };
		expect(offeredBy(table([there]), table([tapped]), 0)).toEqual([]);
	});
	it("not what is already linked, nor face down", () => {
		const l = {
			effect: { source: 1, offer: 0, lasts: { type: "whileSource" } },
		} as unknown as LinkedView;
		expect(offeredBy(table([hand]), table([there], { linked: [l] }), 0)).toEqual([]);
		expect(visibleOffers({ ...there, faceDown: true })).toEqual([]);
	});
	it("an equipment, on attaching it and not on entering", () => {
		const eq = { kind: "Artifact — Equipment", offers: [sledge] };
		const loose = card(2, "battlefield", eq);
		expect(offeredBy(table([card(2, "hand", eq)]), table([loose]), 0)).toEqual([]);
		const on = card(2, "battlefield", eq, { attachedTo: 1 });
		expect(offeredBy(table([loose]), table([on]), 0)).toEqual([{ card: 2, i: 0 }]);
	});
	it("a spell, when it leaves the stack", () => {
		const spell = { kind: "Instant", offers: [pump] };
		const from = table([card(3, "stack", spell)]);
		expect(offeredBy(from, table([card(3, "graveyard", spell)]), 0)).toEqual([{ card: 3, i: 0 }]);
	});
	it("a game saved before brings only the fixed bonus of an equipment", () => {
		const o = offersOf({ ...INFO, flatBonus: [2, 2] });
		expect(offerText(o[0], t)).toBe("+2/+2 → What it is attached to");
		expect(offersOf(INFO)).toEqual([]);
	});
	it("«of the chosen type» adds the type to the group", () => {
		const e = effectOf({ i: 0, offer: { ...lord, chooseType: true } }, 1, 0, "Merfolk");
		expect(e?.to.type === "group" && e.to.filter.types).toEqual(["Elf", "Creature", "Merfolk"]);
	});
});

describe("in words", () => {
	it("whom and what", () => {
		expect(filterText({ ...NO_FILTER, other: true, types: ["Elf", "Creature"] }, t)).toBe(
			"My others · Elf",
		);
		expect(givesText({ ...NOTHING, power: fixed(1), traits: ["Flying"] }, t)).toBe(
			"+1/+0 · Flying",
		);
		expect(offerText(pump, t)).toBe("+1/+1 → My others · Elf · Until end of turn");
	});
});

describe("who and which", () => {
	it("online, whoever made it or controls its source manages an effect", () => {
		const closed = {
			othersBattlefieldProtected: true,
			everyoneTouchesEverything: false,
		} as Table["options"];
		const m = { ...table([card(1, "battlefield")]), options: closed };
		expect(mayManage(m, 1, 1)).toBe(true);
		expect(mayManage(m, 1, null)).toBe(false);
		expect(mayManage({ ...m, options: null }, 1, null)).toBe(true);
	});
	it("the types in play, the most repeated first", () => {
		const cards = [
			card(1, "battlefield"),
			card(2, "battlefield", { kind: "Creature — Elf" }),
			card(3, "battlefield", { kind: "Artifact", isCreature: false }),
		];
		expect(subtypesInPlay(table(cards).cards, 0)).toEqual(["Elf", "Druid"]);
	});
});

describe("what the combat assistance counts by itself", () => {
	const given = [{ source: 9, traits: ["Can't be blocked"] }];
	it("is shown once, and not over what the card already has", () => {
		const linked = [{ kind: "Flying", temporary: true }];
		const kinds = (c: CardView) => traitsFromOthers(c, linked).map((x) => x.kind);
		expect(kinds(card(1, "battlefield", {}, { given }))).toEqual(["Flying", "Can't be blocked"]);
		expect(kinds(card(1, "battlefield", {}, { given, keywords: ["Can't be blocked"] }))).toEqual([
			"Flying",
		]);
		const own = { combatTraits: [["Can't be blocked"]] };
		expect(kinds(card(1, "battlefield", own, { given }))).toEqual(["Flying"]);
	});
	it("is gathered by the card it comes from", () => {
		const cards = table([
			card(1, "battlefield", {}, { given }),
			card(2, "battlefield"),
			card(3, "battlefield", {}, { given }),
		]).cards;
		expect(automatic(cards)).toEqual([{ source: 9, traits: ["Can't be blocked"], cards: [1, 3] }]);
	});
	it("only with the assistance on, and of a card it knows", () => {
		const known = card(1, "battlefield", { combatEffect: 0 } as unknown as Partial<CardInfo>);
		expect(countedByItself(known, true)).toBe(true);
		expect(countedByItself(known, false)).toBe(false);
		expect(countedByItself(card(2, "battlefield"), true)).toBe(false);
	});
});
