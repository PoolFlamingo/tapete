import { useEffect, useRef, useState } from "react";

/**
 * **Vistas previas en tiempo real.** Lo que pinta Rust (una carta diseñada,
 * una carta retocada) se pide al ritmo al que cambia, no al soltar:
 *
 * - `CargaUltima` carga imágenes de una en una y, si mientras tanto se piden
 *   varias, solo la última: nunca se acumulan peticiones viejas.
 * - `useImagenViva` deja en pantalla la última imagen ya cargada hasta que
 *   llega la nueva, así no parpadea ni se queda en blanco al arrastrar.
 * - `useRafaga` dice si un valor está cambiando seguido (arrastrando), para
 *   pedir entretanto una imagen más pequeña y rápida.
 * - `useAlRitmo` deja pasar un valor como mucho cada `ms`, con el último
 *   siempre al final (no espera a que se deje de mover).
 */

export type Loader = (url: string, ready: (ok: boolean) => void) => void;

/** Carga en el navegador: el `Image` deja la imagen en la caché para el `<img>`. */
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
		/** Se llama con cada imagen que termina bien, en orden de petición. */
		private readonly onLoad: (url: string) => void,
		private readonly onBusyChange: (busy: boolean) => void = () => {},
	) {}

	pedir(url: string) {
		if (this.enCurso !== null) {
			// La que está en marcha termina; después va solo la última pedida.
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

/** La imagen que se ve: la última cargada de las pedidas (o ninguna). */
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

/** `true` mientras `valor` cambie más a menudo que cada `ms`; vuelve a `false` al parar. */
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

/** `valor`, pero cambiando como mucho cada `ms` (el último llega siempre). */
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
