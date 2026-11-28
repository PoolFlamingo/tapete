/**
 * **A rate limit** for what is sent live: lets through at most one call every
 * `everyMs`. `force` always passes (the last point of a drag must not be lost)
 * and counts as the last one.
 */
export function createLimiter(everyMs: number, timer: () => number = () => performance.now()) {
	let last = Number.NEGATIVE_INFINITY;
	return (force = false): boolean => {
		const now = timer();
		if (!force && now - last < everyMs) return false;
		last = now;
		return true;
	};
}
