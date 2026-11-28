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
	numbers: "#ffffff",
	finish: "smooth",
	image: null,
	coin: "gold",
};

type State = {
	view: DiceLookView | null;
	load: () => Promise<void>;
	set: (a: DiceLook) => Promise<void>;
	/** An image from the computer (or none, with `null`). */
	setImage: (path: string | null) => Promise<void>;
};

let loading: Promise<void> | null = null;

export const useDiceAppearance = create<State>((set) => ({
	view: null,
	load: () => {
		loading ??= call("table_dice_get", {})
			.then((view) => set({ view: view }))
			.catch(() => {
				loading = null;
			});
		return loading;
	},
	set: async (appearance) => set({ view: await call("table_dice_set", { look: appearance }) }),
	setImage: async (path) => set({ view: await call("table_dice_image", { path: path }) }),
}));

/** What each level needs to paint a roll. */
export type DiceStyle = {
	color: string;
	numbers: string;
	/** The stroke around the numbers so that they read on any background. */
	outline: string;
	finish: DiceFinish;
	/** The custom image (`data:` URL), which covers the color and the finish. */
	image: string | null;
	coin: Metal;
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
		actor != null ? (s.players[actor]?.color ?? FALLBACK_COLOR) : FALLBACK_COLOR,
	);
	const me = useTable((s) => s.me);
	const several = useTable((s) => s.seats.length > 1);
	const offline = useNet((s) => s.role === null);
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
	const a = isMine && view ? view.look : FACTORY_APPEARANCE;
	return {
		color: a.color ?? playerColor,
		numbers: a.numbers,
		outline: isLight(a.numbers) ? "rgba(0,0,0,.55)" : "rgba(255,255,255,.6)",
		finish: a.finish,
		image: isMine && view ? view.image : null,
		coin: a.coin,
	};
}

/** A style's key (so as not to repaint its background). */
export function styleKey(e: DiceStyle): string {
	return `${e.color}|${e.finish}|${e.image ? e.image.length + e.image.slice(-32) : ""}`;
}

/** The colors of each coin metal. */
export const METALS: Record<
	Metal,
	{ light: string; dark: string; border: string; edge: string; symbol: string; stroke: string }
> = {
	gold: {
		light: "#f8d77a",
		dark: "#b8862b",
		border: "#9a6f1f",
		edge: "#c9992f",
		symbol: "#ffffff",
		stroke: "rgba(80,50,0,.55)",
	},
	silver: {
		light: "#f4f6f8",
		dark: "#99a2ac",
		border: "#7b838c",
		edge: "#b9c0c8",
		symbol: "#5d656e",
		stroke: "rgba(255,255,255,.7)",
	},
	copper: {
		light: "#f2b48a",
		dark: "#a4532c",
		border: "#87411f",
		edge: "#b8653a",
		symbol: "#fff1e6",
		stroke: "rgba(70,25,0,.55)",
	},
};
