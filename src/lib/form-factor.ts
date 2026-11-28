import { useSyncExternalStore } from "react";
import type { Platform } from "@/bindings/Platform";
import { call } from "@/lib/ipc";

/**
 * What kind of screen the app is on and how it is touched. A single interface that changes
 * its layout accordingly (no separate screens for phones).
 *
 * The width is the window's in CSS px (on Android, dp): under 640 is phone and under 1024,
 * tablet. A narrow desktop window may come out as “tablet” on purpose: it is the same layout.
 */
export type DeviceSize = "escritorio" | "tableta" | "movil";

export interface FormFactor {
	tamano: DeviceSize;
	/** Touched with a finger (there is no hovering mouse or right click). */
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

/** Development only: forces the form factor (`VITE_PB_FORMATO=movil|tableta`). */
export function forcedFormFactor(value: string | undefined): DeviceSize | null {
	return value === "movil" || value === "tableta" ? value : null;
}

export interface Measurements {
	ancho: number;
	alto: number;
	/** `(pointer: coarse)`: the primary pointer is a finger. */
	puntero_grueso: boolean;
	plataforma: Platform | null;
	forzado: DeviceSize | null;
}

/**
 * With a finger, a short side under 600 dp is a phone even if sideways (914 × 411 dp is more
 * than 640 wide): it is Android's `sw600dp` rule. Without it, a rotated phone would come out
 * as “tablet” and the table, which is played in landscape, would never get its phone format.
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

// ── The hook ─────────────────────────────────────────────────────────────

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

/** The `useFormFactor` subscription, stable (a new one on every render would make
 *  React subscribe and unsubscribe every time). */
function subscribeHook(notify: () => void) {
	return subscribe(() => {
		markHtml(currentFormFactor());
		notify();
	});
}

/** The screen's form factor, kept up to date on rotation or resize. */
export function useFormFactor(): FormFactor {
	return useSyncExternalStore(subscribeHook, currentFormFactor, currentFormFactor);
}
