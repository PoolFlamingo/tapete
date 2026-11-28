import { useSyncExternalStore } from "react";
import type { Platform } from "@/bindings/Platform";
import { call } from "@/lib/ipc";

/**
 * En qué tipo de pantalla está la app y cómo se toca. Una sola interfaz que
 * cambia de disposición según esto (nada de pantallas aparte para el móvil).
 *
 * El ancho es el de la ventana en px de CSS (en Android, dp): menos de 640 es
 * móvil y menos de 1024, tableta. Una ventana de escritorio estrecha puede
 * salir como «tableta» a propósito: es la misma disposición.
 */
export type DeviceSize = "escritorio" | "tableta" | "movil";

export interface FormFactor {
	tamano: DeviceSize;
	/** Se toca con el dedo (no hay ratón encima ni clic derecho). */
	tactil: boolean;
	horizontal: boolean;
}

export const MOBILE_BREAKPOINT = 640;
export const TABLET_BREAKPOINT = 1024;

export function sizeForWidth(width: number): DeviceSize {
	if (width < MOBILE_BREAKPOINT) return "movil";
	if (width < TABLET_BREAKPOINT) return "tableta";
	return "escritorio";
}

/** Solo en desarrollo: fuerza el formato (`VITE_PB_FORMATO=movil|tableta`). */
export function forcedFormFactor(value: string | undefined): DeviceSize | null {
	return value === "movil" || value === "tableta" ? value : null;
}

export interface Measurements {
	ancho: number;
	alto: number;
	/** `(pointer: coarse)`: el puntero principal es un dedo. */
	puntero_grueso: boolean;
	plataforma: Platform | null;
	forzado: DeviceSize | null;
}

/**
 * Con el dedo, un lado corto de menos de 600 dp es un teléfono aunque esté de
 * lado (914 × 411 dp mide más de 640 de ancho): es la regla `sw600dp` de
 * Android. Sin ella, un móvil girado saldría como «tableta» y la mesa, que se
 * juega en horizontal, nunca tendría su formato de móvil.
 */
export const MOBILE_SHORT_SIDE = 600;

export function formFactorFor(m: Measurements): FormFactor {
	const realMobile = m.plataforma === "android" || m.plataforma === "ios";
	const touch = m.puntero_grueso || realMobile || m.forzado !== null;
	const phoneSized = touch && Math.min(m.ancho, m.alto) < MOBILE_SHORT_SIDE;
	const size = m.forzado ?? (phoneSized ? "movil" : sizeForWidth(m.ancho));
	return {
		tamano: size,
		tactil: touch,
		horizontal: m.ancho >= m.alto,
	};
}

// ── El hook ──────────────────────────────────────────────────────────────

let platform: Platform | null = null;
let loading = false;
let current: FormFactor | null = null;
const listeners = new Set<() => void>();
let isBound = false;

function measure(): FormFactor {
	const w = typeof window === "undefined" ? undefined : window;
	return formFactorFor({
		ancho: w?.innerWidth ?? TABLET_BREAKPOINT,
		alto: w?.innerHeight ?? 0,
		puntero_grueso: w?.matchMedia?.("(pointer: coarse)").matches ?? false,
		plataforma: platform,
		forzado: import.meta.env.DEV ? forcedFormFactor(import.meta.env.VITE_PB_FORMATO) : null,
	});
}

function refresh() {
	const n = measure();
	if (
		current &&
		n.tamano === current.tamano &&
		n.tactil === current.tactil &&
		n.horizontal === current.horizontal
	) {
		return;
	}
	current = n;
	for (const f of listeners) f();
}

function markHtml(f: FormFactor) {
	if (typeof document === "undefined") return;
	const root = document.documentElement;
	root.dataset.formato = f.tamano;
	if (f.tactil) root.dataset.tactil = "";
	else delete root.dataset.tactil;
}

function subscribe(notify: () => void) {
	listeners.add(notify);
	if (!isBound && typeof window !== "undefined") {
		isBound = true;
		window.addEventListener("resize", refresh);
		window.addEventListener("orientationchange", refresh);
		window.matchMedia?.("(pointer: coarse)").addEventListener?.("change", refresh);
		if (!loading) {
			loading = true;
			call("app_platform")
				.then((p) => {
					platform = p;
					refresh();
				})
				.catch(() => {});
		}
	}
	return () => {
		listeners.delete(notify);
	};
}

export function currentFormFactor(): FormFactor {
	if (!current) {
		current = measure();
		markHtml(current);
	}
	return current;
}

/** La suscripción de `useFormato`, estable (una nueva en cada render haría
 *  que React se suscribiera y se desuscribiera cada vez). */
function subscribeHook(notify: () => void) {
	return subscribe(() => {
		markHtml(currentFormFactor());
		notify();
	});
}

/** El formato de la pantalla, al día al girarla o cambiar el tamaño. */
export function useFormFactor(): FormFactor {
	return useSyncExternalStore(subscribeHook, currentFormFactor, currentFormFactor);
}
