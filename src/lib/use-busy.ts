import { useCallback, useRef, useState } from "react";

/**
 * For buttons that start something that takes a while (requesting friendship, accepting,
 * inviting…): `ocupado` while it lasts, and `envolver(f)` does not let it start again until
 * it finishes (a double click does not do it twice).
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
