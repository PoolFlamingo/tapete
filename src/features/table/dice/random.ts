/**
 * **The animation's randomness**, from the event's `semillaAnimacion` (set by
 * the engine): where each die comes in, with what push and what spin. Without
 * `Math.sin`/`Math.cos` or `Math.random`: only sums and products, so that the
 * same figures come out in every web view and Rapier (the deterministic build)
 * gives the same animation.
 */

/** mulberry32: a small, fast 32-bit generator. */
export function generator(seed: number): () => number {
	let s = seed >>> 0;
	return () => {
		s = (s + 0x6d2b79f5) >>> 0;
		let t = s;
		t = Math.imul(t ^ (t >>> 15), t | 1);
		t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
		return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
	};
}

/** A number between `a` and `b`. */
export const between = (r: () => number, a: number, b: number) => a + (b - a) * r();

/**
 * A random rotation (unit quaternion `[x, y, z, w]`): four numbers between −1
 * and 1 inside the unit ball, normalized (without trigonometry).
 */
export function randomRotation(r: () => number): [number, number, number, number] {
	for (let i = 0; i < 64; i++) {
		const q = [r() * 2 - 1, r() * 2 - 1, r() * 2 - 1, r() * 2 - 1];
		const n = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
		if (n > 0.01 && n <= 1) {
			const k = 1 / Math.sqrt(n);
			return [q[0] * k, q[1] * k, q[2] * k, q[3] * k];
		}
	}
	return [0, 0, 0, 1];
}

/** Rotates vector `v` by quaternion `q` (`[x, y, z, w]`). */
export function rotate(
	q: ArrayLike<number>,
	v: readonly [number, number, number],
): [number, number, number] {
	const [x, y, z, w] = [q[0], q[1], q[2], q[3]];
	// t = 2 · (q.xyz × v)
	const tx = 2 * (y * v[2] - z * v[1]);
	const ty = 2 * (z * v[0] - x * v[2]);
	const tz = 2 * (x * v[1] - y * v[0]);
	// v' = v + w·t + q.xyz × t
	return [
		v[0] + w * tx + (y * tz - z * ty),
		v[1] + w * ty + (z * tx - x * tz),
		v[2] + w * tz + (x * ty - y * tx),
	];
}
