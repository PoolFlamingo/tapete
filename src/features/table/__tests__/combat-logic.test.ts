import { describe, expect, it } from "vitest";
import type { CombatOutcome } from "@/bindings/CombatOutcome";
import type { Fight } from "@/bindings/Fight";
import {
	alreadyTapped,
	corrected,
	creaturesOf,
	deathsOf,
	fightSignature,
	fightsFor,
	hasTrait,
	isAttacking,
	myDeaths,
	receivedBy,
	toTapOnAttack,
} from "../combat-logic";

const card = (
	id: number,
	power: number,
	o: Partial<{
		controller: number;
		zone: string;
		tapped: boolean;
		keywords: string[];
		own: string[];
		grants: string[];
		attachedTo: number;
		faceDown: boolean;
	}> = {},
) =>
	({
		id,
		controller: o.controller ?? 0,
		zone: { type: "owned", player: o.controller ?? 0, zone: o.zone ?? "battlefield" },
		counters: {},
		keywords: o.keywords ?? [],
		tapped: o.tapped ?? false,
		faceDown: o.faceDown ?? false,
		face: 0,
		attachedTo: o.attachedTo ?? null,
		pt: { fixed: null, others: [0, 0], untilEndOfTurn: [0, 0] },
		origin: {
			info: {
				power: String(power),
				toughness: "3",
				isCommander: false,
				combatTraits: o.own ? [o.own] : undefined,
				grants: o.grants,
			},
		},
	}) as never;

const fight = (o: Partial<Fight>): Fight => ({
	defender: { type: "player", id: 1 },
	confirmer: 1,
	attackers: [],
	warnings: [],
	outcome: { hits: [], gains: [], counters: [], dies: [] },
	...o,
});

describe("creaturesOf", () => {
	it("mine, on the battlefield and with power and toughness", () => {
		const cards = {
			1: card(1, 2),
			2: card(2, 2, { controller: 1 }),
			3: card(3, 2, { zone: "hand" }),
		};
		expect(creaturesOf([1, 2, 3, 9], cards, 0)).toEqual([1]);
	});
});

describe("traits the screen sees", () => {
	it("its own, the keyword counters (temporary too) and what its equipment gives", () => {
		const cards = {
			1: card(1, 2, { own: ["Flying"], keywords: ["~Vigilance"] }),
			2: card(2, 0, { grants: ["Trample"], attachedTo: 1 }),
			3: card(3, 2, { own: ["Flying"], faceDown: true }),
		};
		expect(hasTrait(cards[1], cards, "Flying")).toBe(true);
		expect(hasTrait(cards[1], cards, "vigilance")).toBe(true);
		expect(hasTrait(cards[1], cards, "Trample")).toBe(true);
		expect(hasTrait(cards[1], cards, "Lifelink")).toBe(false);
		expect(hasTrait(cards[3], cards, "Flying")).toBe(false);
	});

	it("attacking taps who has no vigilance and was untapped; the tapped ones warn", () => {
		const cards = {
			1: card(1, 2),
			2: card(2, 2, { keywords: ["Vigilance"] }),
			3: card(3, 2, { tapped: true }),
		};
		expect(toTapOnAttack([1, 2, 3], cards)).toEqual([1]);
		expect(alreadyTapped([1, 2, 3], cards)).toEqual([3]);
	});
});

describe("which combats are mine", () => {
	const cards = { 1: card(1, 3, { controller: 0 }), 2: card(2, 2, { controller: 1 }) };
	const f = fight({
		attackers: [
			{
				card: 1,
				count: 1,
				target: { type: "player", id: 1 },
				power: 3,
				toughness: 3,
				damage: 3,
				byToughness: false,
				blockers: [2],
				traits: [],
			},
		],
	});
	it("the defender confirms; the attacker watches; a stranger sees nothing", () => {
		expect(fightsFor([f], 1, cards).confirm).toEqual([f]);
		expect(fightsFor([f], 0, cards).watch).toEqual([f]);
		const nobody = fightsFor([f], 2, cards);
		expect(nobody.confirm.length + nobody.watch.length).toBe(0);
		// A spectator watches everything.
		expect(fightsFor([f], null, cards).watch).toEqual([f]);
		// On one device (a local game) whoever holds it confirms.
		expect(fightsFor([f], 0, cards, true).confirm).toEqual([f]);
	});
	it("the signature changes with the blocks", () => {
		const other = fight({ attackers: [{ ...f.attackers[0], blockers: [] }] });
		expect(fightSignature(f)).not.toBe(fightSignature(other));
	});
});

describe("the totals the defender corrects", () => {
	const outcome: CombatOutcome = {
		hits: [
			{
				to: { type: "player", id: 1 },
				life: 4,
				poison: 1,
				commander: [{ card: 7, damage: 3, takesLife: true }],
			},
		],
		gains: [[0, 2]],
		counters: [],
		dies: [],
	};
	const me = { type: "player", id: 1 } as const;
	it("the life lost counts the commanders'", () => {
		expect(receivedBy(outcome, me)).toEqual({ life: 7, poison: 1, fromCommanders: 3 });
	});
	it("correcting keeps the commander damage and changes the rest", () => {
		const c = corrected(outcome, me, { life: 5, poison: 0 });
		expect(c.hits[0]).toMatchObject({ life: 2, poison: 0, commander: outcome.hits[0].commander });
		expect(receivedBy(c, me).life).toBe(5);
		expect(c.gains).toEqual(outcome.gains);
	});
	it("never below zero, and from nothing a hit is created", () => {
		expect(corrected(outcome, me, { life: 1, poison: 0 }).hits[0].life).toBe(0);
		const empty: CombatOutcome = { hits: [], gains: [], counters: [], dies: [] };
		expect(corrected(empty, me, { life: 2, poison: 0 }).hits).toEqual([
			{ to: me, commander: [], life: 2, poison: 0 },
		]);
		expect(corrected(empty, me, { life: 0, poison: 0 }).hits).toEqual([]);
	});
});

describe("what would die", () => {
	it("only mine and still on the battlefield", () => {
		const cards = {
			1: card(1, 2),
			2: card(2, 2, { controller: 1 }),
			3: card(3, 2, { zone: "graveyard" }),
		};
		expect(myDeaths([1, 2, 3], cards, 0)).toEqual([1]);
		expect(myDeaths([1], cards, null)).toEqual([]);
		// On one device (a local game), everyone's.
		expect(myDeaths([1, 2, 3], cards, 0, true)).toEqual([1, 2]);
	});
});

describe("deathsOf", () => {
	const pile = (amount: number, toughness: number) =>
		({ ...(card(7, 2) as object), amount, pt: { fixed: [2, toughness] } }) as never;
	it("of a pile of tokens only the one that fought dies", () => {
		const cards = { 7: pile(3, 2), 8: card(8, 2) };
		expect(deathsOf([7, 8], cards)).toEqual({ whole: [8], fromPile: [7] });
	});
	it("with toughness 0 the whole pile dies, and one alone goes to the graveyard", () => {
		expect(deathsOf([7], { 7: pile(3, 0) })).toEqual({ whole: [7], fromPile: [] });
		expect(deathsOf([7], { 7: pile(1, 2) })).toEqual({ whole: [7], fromPile: [] });
	});
});

describe("isAttacking", () => {
	it("says when choosing blockers for a creature no longer makes sense", () => {
		const attacker = { card: 7, blockers: [], count: 1 } as never;
		expect(isAttacking([fight({}), fight({ attackers: [attacker] })], 7)).toBe(true);
		expect(isAttacking([fight({ attackers: [attacker] })], 8)).toBe(false);
		// Confirmed or undone: there is no combat left.
		expect(isAttacking([], 7)).toBe(false);
	});
});
