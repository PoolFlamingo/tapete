import { describe, expect, it } from "vitest";
import type { CardChanges } from "../card-changes";
import { FLIP_MS, fxFrom, MAX_CARDS, SLIDE_MS, staggerDelay, TRANSFORM_MS } from "../card-fx";
import { flipKeyframes, gleamDelay } from "../card-plane";
import { FLIP_PERSPECTIVE } from "../depth";
import { DRAW_DURATION, drawDelay } from "../flip";

const NOTHING: CardChanges = {
	player: 0,
	drawing: false,
	flips: [],
	landed: [],
	created: [],
	buried: [],
	exiled: [],
	bumped: [],
	left: [],
};
const from = { type: "generic" } as const;
const flip = (id: number, kind: "turn" | "transform" | "reveal" = "turn") => ({
	id,
	kind,
	from,
	source: null,
});
const many = (n: number) => Array.from({ length: n }, (_, i) => i + 1);

describe("how long the effects take", () => {
	it("transforming takes longer than turning over, and neither makes anyone wait", () => {
		const fx = fxFrom({ ...NOTHING, flips: [flip(1), flip(2, "transform")] }, 0);
		expect(fx[1]?.flip?.duration).toBe(FLIP_MS);
		expect(fx[2]?.flip?.duration).toBe(TRANSFORM_MS);
		expect(TRANSFORM_MS).toBeLessThanOrEqual(400);
	});
	it("many at once are a wave that lasts the same, with a limit of cards", () => {
		const fx = fxFrom({ ...NOTHING, flips: many(40).map((id) => flip(id)) }, 0);
		expect(Object.keys(fx)).toHaveLength(MAX_CARDS);
		for (const x of Object.values(fx)) expect(x.delay).toBeLessThanOrEqual(240);
		expect(staggerDelay(39, 40)).toBeLessThanOrEqual(240);
		expect(drawDelay(39, 40)).toBeLessThanOrEqual(560);
	});
	it("a drawn card turns over while it flies: same wait and same time", () => {
		const fx = fxFrom({ ...NOTHING, drawing: true, flips: [flip(5), flip(6)] }, 0, (id) =>
			drawDelay(id - 5, 2),
		);
		expect(fx[6]?.delay).toBe(drawDelay(1, 2));
		expect(fx[6]?.flip?.duration).toBe(DRAW_DURATION);
	});
	it("a card can turn over and land with the same event", () => {
		const fx = fxFrom(
			{ ...NOTHING, flips: [flip(1, "reveal")], landed: [{ id: 1, commander: true }] },
			0,
		);
		expect(fx[1]?.flip?.kind).toBe("reveal");
		expect(fx[1]?.land?.commander).toBe(true);
	});
});

describe("the turn", () => {
	it("is a single plane that changes side on its edge, seen from afar", () => {
		const frames = flipKeyframes();
		const angle = (f: Keyframe | undefined) =>
			Number(/rotateY\((-?\d+)deg\)/.exec(String(f?.transform))?.[1]);
		expect(frames.map(angle)).toEqual([0, 90, -90, 0]);
		expect(frames[1]?.offset).toBe(frames[2]?.offset);
		// The first 3D version, with a close perspective, looked bad (Pablo, 2026-12-06).
		expect(FLIP_PERSPECTIVE).toBeGreaterThanOrEqual(1000);
	});
});

describe("the gleam", () => {
	const land = { commander: false, gleam: 0 };
	it("crosses what transforms and what lands, and nothing else", () => {
		const fx = fxFrom({ ...NOTHING, flips: [flip(1), flip(2, "transform")] }, 0);
		expect(gleamDelay(fx[1] ?? { delay: 0 }, 0)).toBeNull();
		expect(gleamDelay(fx[2] ?? { delay: 0 }, 0)).not.toBeNull();
		expect(gleamDelay({ delay: 0, land }, 0)).not.toBeNull();
	});
	it("waits for the card to arrive, and for its face if it is turning over", () => {
		expect(gleamDelay({ delay: 0, land }, SLIDE_MS)).toBeGreaterThan(SLIDE_MS);
		const slow = { from, kind: "reveal", duration: 2000 } as const;
		expect(gleamDelay({ delay: 0, land, flip: slow }, SLIDE_MS)).toBe(1200);
	});
	it("many that land at once shine in a wave, not longer than one of flips", () => {
		const landed = many(40).map((id) => ({ id, commander: false }));
		const waits = Object.values(fxFrom({ ...NOTHING, landed }, 0)).map((x) => x.land?.gleam ?? 0);
		expect(waits[0]).toBe(0);
		expect(waits[1]).toBeGreaterThan(0);
		expect(Math.max(...waits)).toBeLessThanOrEqual(240);
	});
});
