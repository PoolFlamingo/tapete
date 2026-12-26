import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";
import type { GeneralView } from "@/bindings/GeneralView";
import type { LinkedView } from "@/bindings/LinkedView";
import type { Table } from "@/stores/table-store";
import {
	attackRemoved,
	dives,
	divingIsPlayed,
	isOnlyDiving,
	surfacedBy,
	surfacing,
} from "../diving";
import { eventText } from "../event-texts";
import { fixed, NOTHING } from "../linked/logic";

const card = (id: number, rest: Partial<CardView> = {}): CardView =>
	({ id, controller: 0, keywords: [], origin: { name: `C${id}`, info: {} }, ...rest }) as CardView;
const linkedTo = (effect: number) => [{ effect, traits: ["Diving"] }] as CardView["linked"];
const seen = (cards: CardView[], attacking: number[] = []) => ({
	cards: Object.fromEntries(cards.map((c) => [c.id, c])) as Table["cards"],
	general: {
		arrows: attacking.map((id) => ({
			kind: "attack",
			from: { type: "card", id },
			to: { type: "player", id: 1 },
		})),
	} as unknown as GeneralView,
});
const event = (action: Action, dealtDamage?: number[]): Event =>
	({
		seq: 1,
		actor: { type: "player", id: 0 },
		change: { type: "action", action, ...(dealtDamage ? { dealtDamage } : {}) },
	}) as unknown as Event;

describe("diving", () => {
	it("is the state of the card, a temporary one or what an effect gives", () => {
		expect(dives(card(1, { keywords: ["Diving"] }))).toBe(true);
		expect(dives(card(1, { keywords: ["~Diving"] }))).toBe(true);
		expect(dives(card(1, { linked: linkedTo(4) }))).toBe(true);
		expect(dives(card(1, { keywords: ["Flying"] }))).toBe(false);
		expect(dives(undefined)).toBe(false);
	});

	it("only «it dives» is the state: with anything else it is an effect", () => {
		const lasts = { type: "combatDamage" } as const;
		const only = { ...NOTHING, traits: ["Diving"] };
		expect(isOnlyDiving(only, lasts)).toBe(true);
		expect(isOnlyDiving(only, { type: "endOfTurn" })).toBe(false);
		expect(isOnlyDiving({ ...only, power: fixed(1) }, lasts)).toBe(false);
		expect(isOnlyDiving({ ...only, traits: ["Diving", "Flying"] }, lasts)).toBe(false);
	});

	it("is known to be played by a card that dives or whose text makes something dive", () => {
		const offers = [
			{ does: { type: "chosen", gives: { ...NOTHING, traits: ["Diving"] }, lasts: {} } },
		];
		const { cards } = seen([
			card(1, { origin: { name: "", info: { offers } } } as unknown as CardView),
		]);
		expect(divingIsPlayed(cards)).toBe(true);
		expect(divingIsPlayed(seen([card(1)]).cards)).toBe(false);
	});

	it("surfacing by hand takes off the state and leaves the effects that give it", () => {
		const { cards } = seen([
			card(1, { keywords: ["Diving", "Flying"] }),
			card(2, { linked: linkedTo(4) }),
			card(3),
		]);
		const linked = [{ effect: { id: 4 } }, { effect: { id: 5 } }] as unknown as LinkedView[];
		expect(surfacing([1, 2, 3], cards, linked)).toEqual([
			{ type: "keywordCounter", cards: [1], keyword: "Diving", value: false },
			{ type: "linkTargets", id: 4, add: [], remove: [2] },
		]);
	});

	it("tells only its controller who has surfaced", () => {
		const before = seen([
			card(1, { keywords: ["Diving"] }),
			card(2, { keywords: ["Diving"], controller: 1 }),
			card(3),
		]);
		const after = seen([card(1), card(2, { controller: 1 }), card(3)]);
		const ev = event({ type: "passTurn" }, [1, 2, 3]);
		expect(surfacedBy(ev, before, after, 0)).toEqual([1]);
		expect(surfacedBy(ev, before, after, 1)).toEqual([2]);
		expect(surfacedBy(event({ type: "passTurn" }), before, after, 0)).toEqual([]);
	});

	it("asks when the attack of one that dives is removed by hand, and not when it goes on", () => {
		const cards = [card(1, { keywords: ["Diving"] }), card(2), card(3, { keywords: ["Diving"] })];
		const before = seen(cards, [1, 1, 2, 3]);
		const all = event({ type: "removeArrows", from: null });
		expect(attackRemoved(all, before, seen(cards), 0)).toEqual([1, 3]);
		// The pile still attacks someone else.
		expect(attackRemoved(all, before, seen(cards, [1]), 0)).toEqual([3]);
		expect(attackRemoved(all, before, seen(cards), 1)).toEqual([]);
		// Passing the turn is not taking it off by hand: the engine decides.
		expect(attackRemoved(event({ type: "passTurn" }), before, seen(cards), 0)).toEqual([]);
	});

	it("the log says who dealt combat damage, once", () => {
		const m = { cards: seen([card(1)]).cards, players: {} } as unknown as Table;
		const t = (s: string, v?: Record<string, string | number>) =>
			s.replace(/\{(\w+)\}/g, (_, k) => String(v?.[k]));
		const inner = { type: "passTurn" } as Action;
		const text = eventText(event({ type: "perPlayer", player: 0, action: inner }, [1]), m, t);
		expect(text.match(/combat damage dealt by C1/g)).toHaveLength(1);
		expect(eventText(event(inner), m, t)).not.toContain("combat damage");
	});
});
