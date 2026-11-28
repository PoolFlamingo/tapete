import { useEffect, useRef, useState } from "react";

/**
 * **Real-time previews.** What Rust paints (a designed card, an edited card) is requested at
 * the rate it changes, not on release:
 *
 * - `LatestLoad` loads images one at a time and, if several are requested meanwhile, only the
 *   last: old requests never pile up.
 * - `useLiveImage` keeps the last loaded image on screen until the new one arrives, so it
 *   neither flickers nor goes blank while dragging.
 * - `useBurst` says whether a value is changing continuously (dragging), to request a smaller,
 *   faster image in the meantime.
 * - `useThrottled` lets a value through at most every `ms`, always with the last one at the
 *   end (it does not wait for movement to stop).
 */

export type Loader = (url: string, ready: (ok: boolean) => void) => void;

/** Loading in the browser: the `Image` leaves the picture in the cache for the `<img>`. */
export const loadInBrowser: Loader = (url, ready) => {
	const img = new Image();
	img.onload = () => ready(true);
	img.onerror = () => ready(false);
	img.src = url;
};

export class LatestLoad {
	private enCurso: string | null = null;
	private siguiente: string | null = null;

	constructor(
		private readonly load: Loader,
		/** Called with each image that finishes well, in request order. */
		private readonly onLoad: (url: string) => void,
		private readonly onBusyChange: (busy: boolean) => void = () => {},
	) {}

	pedir(url: string) {
		if (this.enCurso !== null) {
			// The one in progress finishes; then only the last one requested goes.
			this.siguiente = url === this.enCurso ? null : url;
			return;
		}
		this.onBusyChange(true);
		this.empezar(url);
	}

	private empezar(url: string) {
		this.enCurso = url;
		this.load(url, (ok) => {
			if (ok) this.onLoad(url);
			this.enCurso = null;
			const s = this.siguiente;
			this.siguiente = null;
			if (s !== null) this.empezar(s);
			else this.onBusyChange(false);
		});
	}

	get ocupado() {
		return this.enCurso !== null;
	}
}

/** The image on screen: the last loaded of those requested (or none). */
export function useLiveImage(
	url: string | null,
	load: Loader = loadInBrowser,
): { mostrada: string | null; cargando: boolean } {
	const [shown, setShown] = useState<string | null>(null);
	const [loading, setLoading] = useState(false);
	const alive = useRef(true);
	const payload = useRef<LatestLoad | null>(null);
	if (payload.current === null) {
		payload.current = new LatestLoad(
			load,
			(u) => alive.current && setShown(u),
			(o) => alive.current && setLoading(o),
		);
	}
	useEffect(() => {
		alive.current = true;
		return () => {
			alive.current = false;
		};
	}, []);
	useEffect(() => {
		if (url === null) {
			setShown(null);
			return;
		}
		payload.current?.pedir(url);
	}, [url]);
	return { mostrada: url === null ? null : shown, cargando: loading };
}

/** `true` while `valor` changes more often than every `ms`; back to `false` when it stops. */
export function useBurst(value: unknown, ms = 250): boolean {
	const [burst, setBurst] = useState(false);
	const last = useRef(Number.NEGATIVE_INFINITY);
	const first = useRef(true);
	useEffect(() => {
		if (first.current) {
			first.current = false;
			return;
		}
		const now = performance.now();
		if (now - last.current < ms) setBurst(true);
		last.current = now;
		const id = setTimeout(() => setBurst(false), ms);
		return () => clearTimeout(id);
	}, [value, ms]);
	return burst;
}

/** `valor`, but changing at most every `ms` (the last one always arrives). */
export function useThrottled<T>(value: T, ms = 60): T {
	const [output, setOutput] = useState(value);
	const last = useRef(value);
	const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
	const when = useRef(Number.NEGATIVE_INFINITY);
	last.current = value;
	useEffect(() => {
		if (Object.is(value, output)) return;
		if (timer.current) return;
		const wait = Math.max(0, when.current + ms - performance.now());
		timer.current = setTimeout(() => {
			timer.current = null;
			when.current = performance.now();
			setOutput(last.current);
		}, wait);
	}, [value, output, ms]);
	useEffect(
		() => () => {
			if (timer.current) clearTimeout(timer.current);
		},
		[],
	);
	return output;
}
