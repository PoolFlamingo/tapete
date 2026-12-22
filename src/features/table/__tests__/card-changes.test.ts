import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";
import { type CardSource, cardChanges } from "../card-changes";

const image = (name: string): ImageRef => ({ type: "custom", sha256: name, width: 1, height: 1 });
const BACK = image("back");
const at = (zone: string, player = 0) => ({ type: "owned", player, zone }) as never;

/** A two-faced card on the battlefield of player 0, unless told otherwise. */
function card(id: number, change: Partial<CardView> = {}): CardView {
	return {
		id,
		zone: at("battlefield"),
		owner: 0,
		controller: 0,
		origin: {
			name: `card ${id}`,
			faces: [image(`${id}-front`), image(`${id}-other`)],
			back: BACK,
			info: { isCommander: false, power: "2", toughness: "2" },
		},
		back: BACK,
		face: 0,
		tapped: false,
		faceDown: false,
		counters: {},
		linked: [],
		pt: { fixed: null, others: [0, 0], untilEndOfTurn: [0, 0] },
		pos: { x: 0, y: 0 },
		isToken: false,
		copyOf: null,
		revealed: false,
		...change,
	} as unknown as CardView;
}

function table(
	cards: CardView[],
	zones: Record<string, { count: number; cards?: number[] }> = {},
): CardSource {
	return {
		cards: Object.fromEntries(cards.map((c) => [c.id, c])),
		zones: Object.fromEntries(
			Object.entries(zones).map(([k, z]) => [k, { count: z.count, cards: z.cards ?? null }]),
		),
	};
}

const by = (action: unknown, id = 0) =>
	({ actor: { type: "player", id }, change: { type: "action", action } }) as never;
const run = (b: CardSource, a: CardSource, action: unknown, removed: number[] = []) =>
	cardChanges(b, a, Object.keys(a.cards).map(Number), removed, by(action));

describe("cards that turn over", () => {
	it("face down: from the face that was seen", () => {
		const r = run(table([card(1)]), table([card(1, { faceDown: true })]), { type: "faceDown" });
		expect(r?.flips).toEqual([{ id: 1, kind: "turn", from: image("1-front"), source: null }]);
	});
	it("transforming goes from one face to the other", () => {
		const r = run(table([card(1)]), table([card(1, { face: 1 })]), { type: "switchFace" });
		expect(r?.flips).toEqual([{ id: 1, kind: "transform", from: image("1-front"), source: null }]);
	});
	it("another image of the same side is not a turn (originals in my language, a late image)", () => {
		const other = card(1);
		if (other.origin) other.origin = { ...other.origin, faces: [image("1-in-my-language")] };
		expect(run(table([card(1)]), table([other]), { type: "tap" })).toBeNull();
	});
	it("an undo turns nothing over", () => {
		const ev = { actor: { type: "player", id: 0 }, change: { type: "restore", undone: 3 } };
		const after = table([card(1, { faceDown: true })]);
		expect(cardChanges(table([card(1)]), after, [1], [], ev as never)).toBeNull();
	});
});

describe("nothing hidden is shown", () => {
	it("a card I did not know that is revealed comes from its back", () => {
		const r = run(
			table([], { "1:hand": { count: 4 } }),
			table([card(1, { owner: 1, zone: at("battlefield", 1) })], { "1:hand": { count: 3 } }),
			{ type: "move" },
		);
		expect(r?.flips).toEqual([{ id: 1, kind: "reveal", from: BACK, source: "1:hand" }]);
	});
	it("one that someone else plays face down does not turn: I only ever saw its back", () => {
		const hidden = card(1, { origin: null, faceDown: true, owner: 1, zone: at("battlefield", 1) });
		const r = run(table([]), table([hidden]), { type: "playFaceDown" });
		expect(r?.flips).toEqual([]);
		expect(r?.landed).toEqual([{ id: 1, commander: false }]);
	});
	it("a commander played face down is not announced, not even to its owner", () => {
		const mine = card(1, { zone: at("command") });
		if (mine.origin) mine.origin.info.isCommander = true;
		const r = run(table([mine]), table([{ ...mine, zone: at("battlefield"), faceDown: true }]), {
			type: "move",
		});
		expect(r?.landed).toEqual([{ id: 1, commander: false }]);
	});
	it("looking at the library or searching it turns nothing over", () => {
		const seen = card(1, { zone: at("library") });
		expect(run(table([]), table([seen]), { type: "look" })).toBeNull();
		expect(run(table([]), table([seen]), { type: "scry" })).toBeNull();
	});
	it("the revealed top card does turn over, in its place", () => {
		const r = run(table([]), table([card(1, { zone: at("library"), revealed: true })]), {
			type: "revealTop",
		});
		expect(r?.flips).toEqual([{ id: 1, kind: "reveal", from: BACK, source: null }]);
	});
});

describe("arriving, being created and changing", () => {
	it("lands coming from another zone, not when it moves on the battlefield", () => {
		const r = run(table([card(1, { zone: at("hand") })]), table([card(1)]), { type: "move" });
		expect(r?.landed).toEqual([{ id: 1, commander: false }]);
		expect(run(table([card(1)]), table([card(1, { pos: { x: 9, y: 9 } })]), {})).toBeNull();
	});
	it("lands from every zone, and nothing done to it on the battlefield is landing (its gleam)", () => {
		for (const zone of ["hand", "graveyard", "command", "exile", "library"]) {
			const r = run(table([card(1, { zone: at(zone) })]), table([card(1)]), { type: "move" });
			expect(r?.landed).toEqual([{ id: 1, commander: false }]);
		}
		const done: Partial<CardView>[] = [
			{ pos: { x: 500, y: 900 } as never },
			{ tapped: true },
			{ counters: { "+1/+1": 1 } },
			{ faceDown: true },
			{ phasedOut: true },
			{ attachedTo: 2 as never },
		];
		for (const change of done) {
			const r = run(table([card(1)]), table([card(1, change)]), { type: "move" });
			expect(r?.landed ?? []).toEqual([]);
		}
		// And leaving it is not landing either.
		const gone = run(table([card(1)]), table([card(1, { zone: at("hand") })]), { type: "move" });
		expect(gone?.landed ?? []).toEqual([]);
	});
	it("a card that changes controller does not land again", () => {
		const r = run(table([card(1)]), table([card(1, { zone: at("battlefield", 1) })]), {
			type: "takeControl",
		});
		expect(r).toBeNull();
	});
	it("a copy comes out of its original and a loose token, of nowhere", () => {
		const token = card(2, { isToken: true });
		const copy = run(table([card(1)]), table([card(1), token]), { type: "tokenCopy", cards: [1] });
		expect(copy?.created).toEqual([{ id: 2, from: 1 }]);
		expect(copy?.flips).toEqual([]);
		const loose = run(table([card(1)]), table([card(1), token]), { type: "createToken" });
		expect(loose?.created).toEqual([{ id: 2, from: null }]);
	});
	it("says which counters changed, and the power and toughness with them", () => {
		const b = card(1, { counters: { "+1/+1": 1, charge: 2 } });
		const a = card(1, { counters: { "+1/+1": 2, charge: 2 } });
		expect(run(table([b]), table([a]), { type: "counter" })?.bumped).toEqual([
			{ id: 1, counters: ["+1/+1"], pt: true },
		]);
	});
	it("what is done on behalf of another counts as theirs", () => {
		const r = run(table([card(1)]), table([card(1, { face: 1 })]), {
			type: "perPlayer",
			player: 3,
			action: { type: "switchFace", card: 1 },
		});
		expect(r?.player).toBe(3);
	});
});

describe("cards that leave", () => {
	const dead = (id: number) => card(id, { zone: at("graveyard") });
	it("of a wipe, all but the top one of the graveyard, which is painted", () => {
		const r = run(
			table([card(1), card(2), card(3)], { "0:graveyard": { count: 0, cards: [] } }),
			table([dead(1), dead(2), dead(3)], { "0:graveyard": { count: 3, cards: [1, 2, 3] } }),
			{ type: "move" },
		);
		expect(r?.left.map((x) => x.id)).toEqual([1, 2]);
		expect(r?.left[0]).toEqual({ id: 1, image: image("1-front"), to: "0:graveyard" });
		expect(r?.buried).toEqual([1, 2, 3]);
	});
	it("a token vanishes where it was; a card that goes back to the library goes there", () => {
		const b = table([card(1), card(2, { isToken: true })], { "0:library": { count: 50 } });
		const r = run(b, table([], { "0:library": { count: 51 } }), { type: "move" }, [1, 2]);
		expect(r?.left.map((x) => x.to)).toEqual(["0:library", null]);
	});
});
