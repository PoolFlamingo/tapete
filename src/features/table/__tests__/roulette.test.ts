// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import type { TableView } from "@/bindings/TableView";
import { useUi } from "@/stores/ui-store";
import {
	braking,
	brakingAngle,
	brakingSteps,
	isGameNotStarted,
	SPIN_SPEED,
	sectorPath,
	sectorUnderNeedle,
	truncateName,
} from "../roulette/math";
import {
	angleOf,
	close,
	moveWheel,
	needsRoulette,
	type Spin,
	startSpin,
	stop,
	useRoulette,
} from "../roulette/state";

describe("the who-starts roulette", () => {
	it("always ends on whoever the engine decided, wherever it comes from", () => {
		for (const n of [2, 3, 4, 7, 10]) {
			for (let winner = 0; winner < n; winner++) {
				for (const angle of [0, 17, 359.5, 1234.5]) {
					for (const random of [0, 0.5, 1]) {
						const f = braking(angle, winner, n, random);
						expect(sectorUnderNeedle(f.target, n)).toBe(winner);
					}
				}
			}
		}
	});

	it("gives at least one more turn and no more than two", () => {
		for (const angle of [0, 90, 720.25]) {
			const f = braking(angle, 1, 4, 0.5);
			expect(f.target - angle).toBeGreaterThanOrEqual(360);
			expect(f.target - angle).toBeLessThan(720);
		}
	});

	it("brakes without a jerk: continues at the speed it had and never overshoots", () => {
		const f = braking(100, 0, 4, 0.5);
		const step = 1;
		const speed = ((brakingAngle(f, step) - f.from) / step) * 1000;
		expect(Math.abs(speed - SPIN_SPEED) / SPIN_SPEED).toBeLessThan(0.01);
		let before = f.from;
		for (let ms = 0; ms <= f.ms + 50; ms += 50) {
			const a = brakingAngle(f, ms);
			expect(a).toBeGreaterThanOrEqual(before);
			expect(a).toBeLessThanOrEqual(f.target);
			before = a;
		}
		expect(brakingAngle(f, f.ms)).toBe(f.target);
	});

	it("is drawn in stretches that follow the braking and end where it ends", () => {
		const f = braking(100, 2, 4, 0.5);
		const steps = brakingSteps(f);
		expect(steps[0]).toBe(f.from);
		expect(steps.at(-1)).toBe(f.target);
		// Halfway through each stretch the straight line is less than a degree away.
		const each = f.ms / (steps.length - 1);
		for (let i = 1; i < steps.length; i++) {
			const straight = ((steps[i - 1] ?? 0) + (steps[i] ?? 0)) / 2;
			expect(Math.abs(straight - brakingAngle(f, each * (i - 0.5)))).toBeLessThan(1);
		}
	});

	it("leaves the wheel to the browser's animation, on the same clock as the angle", () => {
		const wheel = document.createElement("div");
		const launched: { frames: number; duration: number; startTime: number | null }[] = [];
		wheel.animate = ((frames: Keyframe[], o: KeyframeAnimationOptions) => {
			const motion = { frames: frames.length, duration: Number(o.duration), startTime: null };
			launched.push(motion);
			return Object.assign(motion, { cancel: () => {} });
		}) as unknown as typeof wheel.animate;
		const spin: Spin = { sectors: [], start: 1000, still: false, stop: null, stopped: false };
		moveWheel(wheel, spin);
		expect(launched[0]).toMatchObject({ frames: 2, duration: 750, startTime: 1000 });
		const braked = braking(angleOf(spin, 1500), 1, 4, 0.5);
		const stopInfo = { winner: 1, mine: false, starter: 1500, braked };
		moveWheel(wheel, { ...spin, stop: stopInfo });
		expect(launched[1]).toMatchObject({ duration: braked.ms, startTime: 1500 });
		expect(wheel.style.transform).toBe(`rotate(${braked.target}deg)`);
		// With less motion, only the result.
		moveWheel(wheel, { ...spin, still: true, stop: { ...stopInfo, braked: { ...braked, ms: 0 } } });
		expect(launched).toHaveLength(2);
	});

	it("takes as long as looks right, neither a blink nor a long wait", () => {
		for (let winner = 0; winner < 10; winner++) {
			const { ms } = braking(33, winner, 10, 0.2);
			expect(ms).toBeGreaterThan(1500);
			expect(ms).toBeLessThan(4000);
		}
	});

	it("a sector's path starts at the center and closes", () => {
		expect(sectorPath(0, 2, 100)).toBe("M0 0 L0.000 -100.000 A100 100 0 0 1 0.000 100.000 Z");
	});

	it("truncates names without splitting an emoji and taking wide letters into account", () => {
		expect(truncateName("Ana", 6)).toBe("Ana");
		const length = truncateName("Bartolomeu de Gusmão", 6);
		expect(length.endsWith("…")).toBe(true);
		expect(length.length).toBeLessThan(13);
		// Japanese ones take up twice the space: fewer fit.
		expect(truncateName("ああああああああ", 4).length).toBeLessThan(6);
		const emoji = truncateName("😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀", 3);
		expect(emoji.endsWith("…")).toBe(true);
		expect(Array.from(emoji).every((c) => c === "😀" || c === "…")).toBe(true);
	});

	const view = (n: number, turnNumber: number, decidedIds: number[] = []) =>
		({
			players: Array.from({ length: n }),
			general: {
				turn: { number: turnNumber },
				mulligan: turnNumber === 0 ? { decided: decidedIds } : null,
			},
		}) as unknown as Pick<TableView, "players" | "general">;

	it("it is only drawn in a multiplayer game that has not started", () => {
		expect(isGameNotStarted(view(2, 0))).toBe(true);
		expect(isGameNotStarted(view(1, 0))).toBe(false);
		// Resuming or coming back: who started was already decided.
		expect(isGameNotStarted(view(2, 3))).toBe(false);
		expect(isGameNotStarted(view(2, 0, [1]))).toBe(false);
	});
});

describe("the roulette state", () => {
	const sectors = [
		{ id: 0, name: "Ana", color: "#f00" },
		{ id: 1, name: "Bea", color: "#00f" },
	];

	it("with fewer than two players there is nothing to draw", () => {
		startSpin(sectors.slice(0, 1));
		expect(useRoulette.getState().rotation).toBeNull();
	});

	it("turned off in Settings it does not show, neither while preparing the table nor with the view", () => {
		const v = {
			players: sectors,
			general: { turn: { number: 0 }, mulligan: { decided: [] } },
		} as unknown as Pick<TableView, "players" | "general">;
		expect(needsRoulette(v)).toBe(true);
		useUi.getState().setTableSettings({ startingRoulette: false });
		expect(needsRoulette(v)).toBe(false);
		startSpin(sectors);
		expect(useRoulette.getState().rotation).toBeNull();
		useUi.getState().setTableSettings({ startingRoulette: true });
	});

	it("spinning and stopping end up removing it and nothing is left waiting", async () => {
		startSpin(sectors);
		const g = useRoulette.getState().rotation;
		expect(g?.stop).toBeNull();
		// The view brings the real names: those rule.
		const done = stop(1, [sectors[0], { ...sectors[1], name: "Beatriz" }], true);
		const braking = useRoulette.getState().rotation;
		expect(braking?.stop?.winner).toBe(1);
		expect(braking?.sectors[1].name).toBe("Beatriz");
		// Closing early (a failure, leaving) does not leave the table unopened.
		close();
		await done;
		expect(useRoulette.getState().rotation).toBeNull();
	});

	it("the angle does not jump when braking starts", () => {
		startSpin(sectors);
		const spin = useRoulette.getState().rotation;
		if (!spin) throw new Error("does not spin");
		const now = spin.start + 1000;
		expect(angleOf(spin, now)).toBeCloseTo(SPIN_SPEED);
		const f = braking(angleOf(spin, now), 0, 2, 0.5);
		const withStop = { ...spin, stop: { winner: 0, mine: false, starter: now, braked: f } };
		expect(angleOf(withStop, now)).toBeCloseTo(SPIN_SPEED);
		close();
	});
});
