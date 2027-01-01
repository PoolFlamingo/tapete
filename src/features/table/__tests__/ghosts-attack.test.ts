import { describe, expect, it } from "vitest";
import type { AttackerView } from "@/bindings/AttackerView";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";
import { eventText } from "../event-texts";
import {
	allGhostsOut,
	groupsOf,
	isAttackWaiting,
	questionBeforePass,
	reasonOf,
	startsFolded,
} from "../ghosts/attack";
import { eventSound } from "../sounds";

const t = (s: string, vars?: Record<string, string | number>) =>
	s.split("##")[0].replace(/\{(\w+)\}/g, (_, k) => String(vars?.[k] ?? ""));

const card = (id: number, seat: number, name = `c${id}`) =>
	({
		id,
		owner: seat,
		controller: seat,
		amount: 1,
		zone: { type: "owned", player: seat, zone: "battlefield" },
		origin: { name, info: { isCreature: true } },
	}) as unknown as CardView;
const attacker = (id: number, damage: number, count = 1) =>
	({ card: id, damage, count, blockers: [], target: { type: "player", id: 0 } }) as never;

const ghost = (seat: number, life = 40) =>
	({ life, visible: true, commanderDamage: {}, board: { seat } }) as never;
const attacks = [
	{ card: 10, to: { type: "player", id: 0 }, damage: 3, why: "open" },
	{ card: 11, to: { type: "card", id: 5 }, damage: 2, why: "safe" },
];
const general = (o: { waiting?: boolean; fights?: unknown[]; deaths?: number[] } = {}) =>
	({
		turn: { number: 5, ghosts: o.waiting ? { attacks, clashes: [] } : undefined },
		ghost: ghost(200),
		extraGhosts: [ghost(201)],
		combat: { fights: o.fights ?? [] },
		combatDeaths: o.deaths ?? [],
	}) as never;
const cards = { 5: card(5, 0, "Jace"), 10: card(10, 200, "Wolf"), 11: card(11, 201, "Bear") };
const fight = {
	attackers: [attacker(10, 3)],
	defender: { type: "player", id: 0 },
};
const table = (g: never, variants: object = { ghosts: { pressure: "realistic" } }) =>
	({ general: g, variants, cards, me: 0 }) as never;

describe("the ghosts' attack", () => {
	it("knows when the turn waits and why each one attacks", () => {
		expect(isAttackWaiting(null)).toBe(false);
		expect(isAttackWaiting(general())).toBe(false);
		expect(isAttackWaiting(general({ waiting: true }))).toBe(true);
		expect(reasonOf(general({ waiting: true }), attacker(11, 2))).toBe("safe");
		expect(reasonOf(general({ waiting: true }), attacker(99, 2))).toBeNull();
	});
	it("stops saying why once it is blocked", () => {
		const blocked = { card: 10, blockers: [5] };
		expect(reasonOf(general({ waiting: true }), blocked)).toBeNull();
	});

	it("groups the attackers by ghost, folded only when they are many", () => {
		const list: AttackerView[] = [attacker(11, 2), attacker(10, 3)];
		const groups = groupsOf(list, cards);
		expect(groups.map((g) => [g.seat, g.damage])).toEqual([
			[200, 3],
			[201, 2],
		]);
		expect(startsFolded(groups)).toBe(false);
		const one = groupsOf(
			[1, 2, 3, 4, 5, 6].map((i) => attacker(i, 1)),
			{},
		);
		expect(startsFolded(one)).toBe(false);
		const many = groups.map((g) => ({ ...g, attackers: [...g.attackers, ...list] }));
		expect(startsFolded(many)).toBe(true);
	});

	it("asks before passing only what would be lost", () => {
		expect(questionBeforePass(table(general()), null)).toBeNull();
		expect(
			questionBeforePass(table(general({ waiting: true, fights: [fight] })), null),
		).toMatchObject({ kind: "damage" });
		// Confirmed, exiled or taken out: there is nothing left to ask.
		expect(questionBeforePass(table(general({ waiting: true })), null)).toBeNull();
		const dead = general({ deaths: [10, 77] });
		expect(questionBeforePass(table(dead), null)).toEqual({ kind: "deaths", ids: [10] });
		expect(questionBeforePass(table(dead), "10")).toBeNull();
		// Without ghosts that fight, everything as before.
		expect(questionBeforePass(table(dead, {}), null)).toBeNull();
	});

	it("notices when none is left", () => {
		const m = (a: number, b: number) =>
			({ general: { ghost: ghost(200, a), extraGhosts: [ghost(201, b)] }, options: null }) as never;
		expect(allGhostsOut(m(0, 3))).toBe(false);
		expect(allGhostsOut(m(0, -2))).toBe(true);
		expect(allGhostsOut({ general: null, options: null })).toBe(false);
	});

	const pass = (ghosts?: object) =>
		({
			seq: 9,
			tMs: 0,
			actor: { type: "player", id: 0 },
			change: { type: "action", action: { type: "passTurn" }, ghosts },
		}) as unknown as Event;
	const played = { turns: [{ seat: 200, land: true, rocks: 0, creatures: [] }] };

	it("still says who attacked when that creature is no longer anywhere", () => {
		const m = { cards: {}, players: { 0: { name: "Ana" } }, general: general() } as never;
		const attacks = [
			{ card: 90, to: { type: "player", id: 0 }, damage: 2, why: "open", name: "Wolf", from: 201 },
		];
		const text = eventText(pass({ type: "turn", turns: [], attacks }), m, t);
		expect(text).toContain("Ghost 2 attacks Ana with Wolf");
	});

	it("writes in the log who attacks whom, and the second pass as my turn", () => {
		const m = { cards, players: { 0: { name: "Ana" } }, general: general() } as never;
		const clashes = [
			{ from: 200, to: 201, with: [10], damage: 4, hurts: true },
			{ from: 201, to: 200, with: [11], damage: 2, hurts: false, dead: [11, 99] },
			// With its names in the event, also what is no longer anywhere.
			{
				from: 200,
				to: 201,
				with: [10],
				damage: 1,
				hurts: true,
				dead: [98, 99],
				deadNames: ["Wolf", ""],
			},
		];
		const ev = pass({ type: "turn", ...played, attacks, clashes });
		expect(eventText(ev, m, t)).toBe(
			"Ana passes the turn · Ghost 1: a land · Ghost 1 attacks Ana with Wolf · " +
				"Ghost 2 attacks Jace with Bear · Ghost 1 attacks Ghost 2: 4 damage · Ghost 2 attacks Ghost 1 (dead: Bear, a card) · Ghost 1 attacks Ghost 2: 1 damage (dead: Wolf, a card)",
		);
		expect(eventText(pass(), m, t)).toBe("Ana starts their turn");
	});

	it("does not sound like my turn while they attack", () => {
		expect(eventSound(pass({ type: "turn", ...played, attacks }), 0, 0)).toBe("turn");
		expect(eventSound(pass({ type: "turn", ...played }), 0, 0)).toBe("yourTurn");
		expect(eventSound(pass(), 0, 0)).toBe("yourTurn");
	});
});
