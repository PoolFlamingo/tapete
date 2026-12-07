import { describe, expect, it } from "vitest";
import { attackersAt, attackSignature, creaturesOf, damageOf } from "../combat-logic";

const card = (
	id: number,
	power: number,
	o: Partial<{ commander: boolean; controller: number; zone: string }> = {},
) =>
	({
		id,
		controller: o.controller ?? 0,
		zone: { type: "owned", player: o.controller ?? 0, zone: o.zone ?? "battlefield" },
		counters: {},
		pt: { fixed: null, others: [0, 0], untilEndOfTurn: [0, 0] },
		origin: { info: { power: String(power), toughness: "3", isCommander: o.commander ?? false } },
	}) as never;

describe("damageOf", () => {
	const attackers = [
		{ id: 1, power: 4, commander: false },
		{ id: 2, power: 5, commander: true },
		{ id: 3, power: 5, commander: false },
	];
	it("adds up all the power and says how much is the commander's", () => {
		expect(damageOf(attackers, 0)).toMatchObject({ total: 14, fromCommanders: 5, life: 9 });
	});
	it("what is blocked comes off the plain creatures first", () => {
		const d = damageOf(attackers, 6);
		expect(d).toMatchObject({ total: 8, fromCommanders: 5, life: 3 });
		expect(d.commanders).toEqual([{ id: 2, damage: 5 }]);
	});
	it("then off the commander's", () => {
		const d = damageOf(attackers, 11);
		expect(d).toMatchObject({ total: 3, fromCommanders: 3, life: 0 });
		expect(d.commanders).toEqual([{ id: 2, damage: 3 }]);
	});
	it("never goes below zero", () => {
		expect(damageOf(attackers, 99).total).toBe(0);
		expect(damageOf(attackers, -5).total).toBe(14);
	});
	it("life plus commander damage is the total (CommanderDamage already takes life off)", () => {
		const d = damageOf(attackers, 2);
		expect(d.life + d.commanders.reduce((n, c) => n + c.damage, 0)).toBe(d.total);
	});
});

describe("attackersAt", () => {
	const cards = { 1: card(1, 3), 2: card(2, 6, { commander: true }) };
	const arrow = (from: number, to: number, kind = "attack") =>
		({
			from: { type: "card", id: from },
			to: { type: "player", id: to },
			kind,
			ofPlayer: 0,
		}) as never;
	it("only attack arrows that point at that player, each creature once", () => {
		const list = attackersAt(
			[arrow(1, 2), arrow(2, 2), arrow(1, 2), arrow(2, 3), arrow(1, 2, "target")],
			cards,
			2,
		);
		expect(list).toEqual([
			{ id: 1, power: 3, commander: false },
			{ id: 2, power: 6, commander: true },
		]);
		expect(attackSignature(list)).toBe("1,2");
	});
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
