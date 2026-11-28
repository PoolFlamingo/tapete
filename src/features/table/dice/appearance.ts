import { useSyncExternalStore } from "react";
import { create } from "zustand";
import type { DiceFinish } from "@/bindings/DiceFinish";
import type { DiceLook } from "@/bindings/DiceLook";
import type { DiceLookView } from "@/bindings/DiceLookView";
import type { Metal } from "@/bindings/Metal";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";

/**
 * **The look of the player's dice and coin** (Settings > Table). Rust stores it
 * (`table/dice.rs`, with the custom image in the blob store); here it is read once
 * and turned into the `DiceStyle` that the three levels paint. It is only paint:
 * the engine decides the result.
 */

export const FACTORY_APPEARANCE: DiceLook = {
	color: null,
	numeros: "#ffffff",
	acabado: "liso",
	imagen: null,
	moneda: "oro",
};

type State = {
	vista: DiceLookView | null;
	cargar: () => Promise<void>;
	poner: (a: DiceLook) => Promise<void>;
	/** An image from the computer (or none, with `null`). */
	ponerImagen: (path: string | null) => Promise<void>;
};

let loading: Promise<void> | null = null;

export const useDiceAppearance = create<State>((set) => ({
	vista: null,
	cargar: () => {
		loading ??= call("table_dice_get", {})
			.then((view) => set({ vista: view }))
			.catch(() => {
				loading = null;
			});
		return loading;
	},
	poner: async (appearance) => set({ vista: await call("table_dice_set", { look: appearance }) }),
	ponerImagen: async (path) => set({ vista: await call("table_dice_image", { path: path }) }),
}));

/** What each level needs to paint a roll. */
export type DiceStyle = {
	color: string;
	numeros: string;
	/** The stroke around the numbers so that they read on any background. */
	contorno: string;
	acabado: DiceFinish;
	/** The custom image (`data:` URL), which covers the color and the finish. */
	imagen: string | null;
	moneda: Metal;
};

/** Light or dark (approximate relative luminance of a `#rrggbb`). */
export function isLight(hex: string): boolean {
	const n = Number.parseInt(hex.slice(1, 7), 16);
	if (Number.isNaN(n)) return true;
	const r = (n >> 16) & 255;
	const g = (n >> 8) & 255;
	const b = n & 255;
	return 0.2126 * r + 0.7152 * g + 0.0722 * b > 140;
}

/** If the theme color cannot be read (no canvas), this violet. */
const FALLBACK_COLOR = "#7c3aed";

/** The current theme's `--primary` as `#rrggbb` (through a canvas: `oklch(…)` works). */
function readAppColor(): string {
	if (typeof document === "undefined") return FALLBACK_COLOR;
	const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
	if (!ctx) return FALLBACK_COLOR;
	const probe = document.createElement("span");
	probe.style.display = "none";
	probe.style.color = "var(--primary)";
	document.body.append(probe);
	const css = getComputedStyle(probe).color;
	probe.remove();
	ctx.fillStyle = "#010203";
	ctx.fillStyle = css;
	if (ctx.fillStyle === "#010203") return FALLBACK_COLOR;
	ctx.fillRect(0, 0, 1, 1);
	const [r = 0, g = 0, b = 0, a = 0] = ctx.getImageData(0, 0, 1, 1).data;
	if (!a) return FALLBACK_COLOR;
	return `#${[r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

let cachedAppColor: string | null = null;

/** The theme is changed on `<html>` (`data-theme`, the `dark` class, variables in `style`). */
function followTheme(notice: () => void): () => void {
	const o = new MutationObserver(() => {
		cachedAppColor = null;
		notice();
	});
	o.observe(document.documentElement, {
		attributes: true,
		attributeFilter: ["class", "data-theme", "style"],
	});
	return () => o.disconnect();
}

/**
 * **Your color** for the dice with "In the player's color": the app's (the
 * theme's primary). It is the one the Settings sample shows and that of your
 * rolls in solitaire and over the network, whatever your seat.
 */
export function useAppColor(): string {
	return useSyncExternalStore(followTheme, () => {
		cachedAppColor ??= readAppColor();
		return cachedAppColor;
	});
}

/**
 * With which color and whether with my look the pieces rolled by `actor` are
 * painted. Mine carry what is in Settings (and, "in the player's color", the
 * app's) in solitaire and over the network; in a local multiplayer game they do
 * not, because everyone plays on this screen: each one rolls with the factory
 * look and the color of their seat, so that it shows who rolled.
 */
export function useRoller(actor: number | null): { color: string; mia: boolean } {
	const fromSeat = useTable((s) =>
		actor != null ? (s.jugadores[actor]?.color ?? FALLBACK_COLOR) : FALLBACK_COLOR,
	);
	const me = useTable((s) => s.yo);
	const several = useTable((s) => s.asientos.length > 1);
	const offline = useNet((s) => s.papel === null);
	const app = useAppColor();
	const mine = !(several && offline) && actor !== null && actor === me;
	return { color: mine ? app : fromSeat, mia: mine };
}

/**
 * The style of a roll: with the player's look if it is theirs (`useRoller`),
 * and otherwise, the factory one with the color of whoever rolled.
 * (Online, each player will send their own.)
 */
export function styleFor(
	view: DiceLookView | null,
	playerColor: string,
	isMine: boolean,
): DiceStyle {
	const a = isMine && view ? view.aspecto : FACTORY_APPEARANCE;
	return {
		color: a.color ?? playerColor,
		numeros: a.numeros,
		contorno: isLight(a.numeros) ? "rgba(0,0,0,.55)" : "rgba(255,255,255,.6)",
		acabado: a.acabado,
		imagen: isMine && view ? view.imagen : null,
		moneda: a.moneda,
	};
}

/** A style's key (so as not to repaint its background). */
export function styleKey(e: DiceStyle): string {
	return `${e.color}|${e.acabado}|${e.imagen ? e.imagen.length + e.imagen.slice(-32) : ""}`;
}

/** The colors of each coin metal. */
export const METALS: Record<
	Metal,
	{ claro: string; oscuro: string; borde: string; canto: string; simbolo: string; trazo: string }
> = {
	oro: {
		claro: "#f8d77a",
		oscuro: "#b8862b",
		borde: "#9a6f1f",
		canto: "#c9992f",
		simbolo: "#ffffff",
		trazo: "rgba(80,50,0,.55)",
	},
	plata: {
		claro: "#f4f6f8",
		oscuro: "#99a2ac",
		borde: "#7b838c",
		canto: "#b9c0c8",
		simbolo: "#5d656e",
		trazo: "rgba(255,255,255,.7)",
	},
	cobre: {
		claro: "#f2b48a",
		oscuro: "#a4532c",
		borde: "#87411f",
		canto: "#b8653a",
		simbolo: "#fff1e6",
		trazo: "rgba(70,25,0,.55)",
	},
};
