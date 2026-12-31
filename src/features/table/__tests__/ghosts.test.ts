import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";
import type { GhostLife } from "@/bindings/GhostLife";
import catalogue from "../../../../src-tauri/crates/table_engine/assets/ghosts/creatures.json";
import { ASPECT_RATIO, layoutBoard, type Rect } from "../board-layout";
import { eventText } from "../event-texts";
import { ghostSpots, packCards, withGhostSide } from "../ghosts/band";
import { CREATURE_NAMES, creatureIcon, withCreatureName } from "../ghosts/creatures";
import { fightingGhosts, lastAnswer, seatName, seatOfEndpoint } from "../ghosts/logic";
import { ghostTurnsText } from "../ghosts/texts";

const t = (s: string, vars?: Record<string, string | number>) =>
	s.split("##")[0].replace(/\{(\w+)\}/g, (_, k) => String(vars?.[k] ?? ""));

const life = (seat: number | null): GhostLife =>
	({
		life: 40,
		visible: true,
		commanderDamage: {},
		...(seat === null ? {} : { board: { seat } }),
	}) as never;
const general = (...seats: (number | null)[]) => ({
	ghost: life(seats[0] ?? null),
	extraGhosts: seats.slice(1).map(life),
});

describe("the ghosts of the table", () => {
	it("knows which ones fight and which seat defends", () => {
		const g = general(200, null, 203);
		expect(fightingGhosts(g).map((f) => [f.other, f.board.seat])).toEqual([
			[null, 200],
			[1, 203],
		]);
		expect(seatOfEndpoint(g, { type: "otherGhost", id: 1 })).toBe(203);
		expect(seatOfEndpoint(g, { type: "otherGhost", id: 0 })).toBeNull();
		expect(seatOfEndpoint(g, { type: "player", id: 0 })).toBeNull();
		expect(fightingGhosts(null)).toEqual([]);
	});

	it("names every seat", () => {
		const players = { 0: { name: "Ana" } };
		expect(seatName({ players, general: general(200) }, 0, t)).toBe("Ana");
		expect(seatName({ players, general: general(200) }, 200, t)).toBe("Ghost");
		// The seat is not the number: ghost 2 may sit at 203.
		expect(seatName({ players, general: general(200, 203) }, 203, t)).toBe("Ghost 2");
		expect(seatName({ players }, 7, t)).toBe("?");
	});
});

describe("whether it was already asked to block", () => {
	const event = (action: object, ghosts?: object) =>
		({ change: { type: "action", action, ghosts } }) as unknown as Event;
	const attack = (id?: number) =>
		event({
			type: "arrow",
			kind: "attack",
			from: { type: "card", id: 1 },
			to: id === undefined ? { type: "ghost" } : { type: "otherGhost", id },
		});
	const blocks = [{ blocker: 5, attacker: 1, why: "wins" }];
	const asked = event(
		{ type: "ghostBlocks", ghost: { type: "ghost" } },
		{ type: "blocks", blocks },
	);
	const GHOST = { type: "ghost" } as const;

	it("remembers the answer until something else attacks it", () => {
		expect(lastAnswer([attack()], GHOST)).toBeNull();
		expect(lastAnswer([attack(), asked], GHOST)).toEqual(blocks);
		expect(lastAnswer([attack(), asked, attack(0)], GHOST)).toEqual(blocks);
		expect(lastAnswer([attack(), asked, attack()], GHOST)).toBeNull();
		expect(lastAnswer([asked, event({ type: "passTurn" })], GHOST)).toBeNull();
		expect(lastAnswer([asked, event({ type: "resolveCombat", against: GHOST })], GHOST)).toBeNull();
		expect(lastAnswer([asked], { type: "otherGhost", id: 0 })).toBeNull();
	});
});

describe("the ghosts' side", () => {
	const ghosts = [
		{ other: null, seat: 200 },
		{ other: 0, seat: 201 },
		{ other: 1, seat: 202 },
	];
	const apart = (a: Rect, b: Rect) =>
		a.x + a.w <= b.x + 0.5 ||
		b.x + b.w <= a.x + 0.5 ||
		a.y + a.h <= b.y + 0.5 ||
		b.y + b.h <= a.y + 0.5;

	it("takes its room from the battlefield, never from the hand", () => {
		for (const [w, h, mobile, horizontal] of [
			[1280, 800, false, true],
			[1920, 1080, false, true],
			[411, 914, true, false],
			[914, 411, true, true],
		] as const) {
			const base = layoutBoard(w, h, 100, mobile, mobile ? 108 : 0);
			const list = mobile ? ghosts.slice(0, 1) : ghosts;
			const layout = withGhostSide(base, list, { mobile, horizontal, top: 48 });
			const side = layout.ghosts;
			if (!side) throw new Error("no side");
			expect(apart(side.rect, layout.battlefield)).toBe(true);
			expect(side.rect.y + side.rect.h).toBeLessThanOrEqual(base.battlefield.h + 0.5);
			expect(layout.battlefield.w * layout.battlefield.h).toBeGreaterThan(
				base.battlefield.w * base.battlefield.h * 0.45,
			);
			for (const c of side.columns) expect(c.cards.h).toBeGreaterThan(60);
		}
	});

	it("without ghosts or room, the board does not change", () => {
		const base = layoutBoard(1280, 800);
		const o = { mobile: false, horizontal: true, top: 48 };
		expect(withGhostSide(base, [], o)).toBe(base);
		const tiny = layoutBoard(300, 180);
		expect(withGhostSide(tiny, ghosts, o)).toBe(tiny);
	});

	it("packs the cards without covering any while they fit", () => {
		const r = { x: 10, y: 20, w: 300, h: 110 };
		for (let n = 1; n <= 12; n++) {
			const tapped = Array.from({ length: n }, (_, i) => i % 4 === 1);
			const { h, spots } = packCards(r, tapped);
			expect(spots).toHaveLength(n);
			const boxes = spots.map((p, i) => {
				const [w, tall] = tapped[i] ? [h, h * ASPECT_RATIO] : [h * ASPECT_RATIO, h];
				return { x: p.x - w / 2, y: p.y - tall / 2, w, h: tall };
			});
			for (const b of boxes) {
				expect(b.x).toBeGreaterThanOrEqual(r.x - 0.5);
				expect(b.x + b.w).toBeLessThanOrEqual(r.x + r.w + 0.5);
				expect(b.y).toBeGreaterThanOrEqual(r.y - 0.5);
				expect(b.y + b.h).toBeLessThanOrEqual(r.y + r.h + 0.5);
			}
			boxes.forEach((a, i) => {
				for (const b of boxes.slice(i + 1)) expect(apart(a, b)).toBe(true);
			});
		}
		// Too many: they overlap, and stay inside.
		const many = packCards({ x: 0, y: 0, w: 120, h: 60 }, Array(30).fill(false));
		expect(many.spots).toHaveLength(30);
		for (const p of many.spots)
			expect(p.x + (many.h * ASPECT_RATIO) / 2).toBeLessThanOrEqual(120.5);
	});

	it("what is attached goes with its creature", () => {
		const card = (id: number, attachedTo: number | null = null) =>
			({ id, attachedTo, groupedUnder: null, tapped: false }) as unknown as CardView;
		const cards = { 1: card(1), 2: card(2), 9: card(9, 2) };
		const column = {
			other: null,
			seat: 200,
			rect: { x: 0, y: 0, w: 300, h: 150 },
			cards: { x: 0, y: 32, w: 300, h: 110 },
		};
		const { spots } = ghostSpots(column, [1, 2, 9], cards);
		const [creature, aura] = [spots.get(2), spots.get(9)];
		if (!creature || !aura) throw new Error("not placed");
		expect(aura.x).toBeLessThan(creature.x);
		expect(aura.z ?? 0).toBeLessThan(creature.z ?? 0);
	});
});

describe("their creatures", () => {
	it("all have a name and an icon here", () => {
		expect([...CREATURE_NAMES].sort()).toEqual(catalogue.map((c) => c.name).sort());
	});

	it("are named in the interface language, and only they are", () => {
		const card = (owner: number) =>
			({
				owner,
				isToken: false,
				origin: { name: "Wolf", faces: [{ type: "generic" }], info: { kind: "Creature — Wolf" } },
			}) as unknown as CardView;
		const es = (s: string) => (s === "Wolf##creature" ? "Lobo" : s);
		expect(withCreatureName(card(200), es).origin?.name).toBe("Lobo");
		const mine = card(0);
		expect(withCreatureName(mine, es)).toBe(mine);
		expect(creatureIcon("Creature — Wolf")).toBe("game-icons:wolf-head");
		expect(creatureIcon(null)).toBe("game-icons:ghost");
	});
});

describe("what the log says", () => {
	const m = {
		players: { 0: { name: "Ana" } },
		cards: { 1: { origin: { name: "Llanowar Elves" } }, 5: { origin: { name: "Wolf" } } },
		general: general(200, 201),
	} as never;
	const said = (action: object, ghosts?: object, actor = 0) =>
		eventText(
			{
				actor: { type: "player", id: actor },
				change: { type: "action", action, moves: [], ghosts },
			} as unknown as Event,
			m,
			t,
		);

	it("tells what each ghost played when the turn passes", () => {
		const turns = [
			{ seat: 200, land: true, rocks: 1, creatures: [{ name: "Wolf", power: 3, toughness: 2 }] },
			{ seat: 201, land: false, rocks: 0, creatures: [] },
		];
		const text = said({ type: "passTurn" }, { type: "turn", turns });
		expect(text).toContain("Ghost 1: a land, a mana rock, Wolf 3/2");
		// One that did nothing is not mentioned.
		expect(text).not.toContain("Ghost 2");
		// The notice over the table keeps quiet about lands and rocks, and about who only played them.
		const notice = (x: object[]) =>
			ghostTurnsText({ type: "turn", turns: x } as never, m, t, { mana: false });
		expect(notice(turns)).toBe("Ghost 1: Wolf 3/2");
		expect(notice([{ ...turns[0], creatures: [] }])).toBe("");
		expect(
			said({ type: "passTurn" }, { type: "turn", turns: [{ ...turns[1], out: true }] }),
		).toContain("Ghost 2: it is out of the game");
	});

	it("names the ghost a token is created for", () => {
		const action = { type: "createToken", from: { type: "free" }, amount: 1, pile: false };
		expect(said({ type: "perPlayer", player: 201, action })).toBe(
			"Ghost 2 creates a token (done by Ana)",
		);
	});

	it("tells who blocks whom, or that it does not", () => {
		const ask = { type: "ghostBlocks", ghost: { type: "otherGhost", id: 0 } };
		const blocks = [{ blocker: 5, attacker: 1, why: "wins" }];
		expect(said(ask, { type: "blocks", blocks })).toBe("Ghost 2: Wolf blocks Llanowar Elves");
		expect(said(ask, { type: "blocks", blocks: [] })).toBe("Ghost 2 doesn't block");
	});
});
