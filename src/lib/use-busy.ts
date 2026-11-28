import { useCallback, useRef, useState } from "react";

/**
 * Para los botones que lanzan algo que tarda (pedir amistad, aceptar,
 * invitar…): `ocupado` mientras dura, y `envolver(f)` no deja empezarlo otra
 * vez hasta que acaba (un doble clic no lo hace dos veces).
 */
export function useBusy(): [boolean, <T>(f: () => Promise<T>) => Promise<T | undefined>] {
	const [busy, setBusy] = useState(false);
	const running = useRef(false);
	const wrap = useCallback(async <T>(f: () => Promise<T>) => {
		if (running.current) return undefined;
		running.current = true;
		setBusy(true);
		try {
			return await f();
		} finally {
			running.current = false;
			setBusy(false);
		}
	}, []);
	return [busy, wrap];
}
