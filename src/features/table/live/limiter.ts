/**
 * **Un límite de ritmo** para lo que se manda en vivo: deja pasar una
 * llamada como mucho cada `cadaMs`. `fuerza` pasa siempre (el último punto
 * de un arrastre no debe perderse) y cuenta como la última.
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
