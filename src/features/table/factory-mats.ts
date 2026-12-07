import type { CSSProperties } from "react";
import { markForTranslation } from "@/components/language-provider";

/**
 * **The factory playmats**: what the board is painted with when the person has not
 * chosen an image. Pure CSS (a vignette and a light gradient, plus a grain of SVG in a
 * `data:` for the cloth), without files or network. It is screen only: it does not
 * travel, so in an online game each one sees their own when the other has no playmat of their own.
 */
export const FACTORY_MATS = ["felt", "slate", "wood", "night", "theme"] as const;
export type FactoryMat = (typeof FACTORY_MATS)[number];

export const DEFAULT_FACTORY_MAT: FactoryMat = "felt";

/** The names the picker shows (source strings, translated by the caller). */
export const FACTORY_MAT_NAMES: Record<FactoryMat, string> = {
	felt: markForTranslation("Green felt"),
	slate: markForTranslation("Slate"),
	wood: markForTranslation("Warm wood"),
	night: markForTranslation("Night blue"),
	theme: markForTranslation("Theme"),
};

/** The colors of each cloth: where the light falls (centre) and the edge. `null` = the theme's. */
const COLORS: Record<FactoryMat, { centre: string; edge: string } | null> = {
	felt: { centre: "#2f6b4a", edge: "#173826" },
	slate: { centre: "#475467", edge: "#1d2430" },
	wood: { centre: "#7a5230", edge: "#3b2614" },
	night: { centre: "#2b3a73", edge: "#0f1534" },
	theme: null,
};

/** A fine grain (fractal noise) painted over the cloth. Not drawn in performance mode. */
export const GRAIN =
	"url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='160' height='160'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='2' stitchTiles='stitch'/%3E%3CfeColorMatrix values='0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 .55 0'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E\")";

/** The cloth's background: a light in the centre falling off towards the edges. */
export function matBackground(mat: FactoryMat): CSSProperties | undefined {
	const c = COLORS[mat];
	if (!c) return undefined;
	return {
		backgroundColor: c.edge,
		backgroundImage: `radial-gradient(ellipse 80% 70% at 50% 42%, ${c.centre} 0%, ${c.edge} 100%)`,
	};
}

/** Whether the chosen one has a cloth to paint (the "Theme" one keeps the old gradient). */
export function hasCloth(mat: FactoryMat): boolean {
	return COLORS[mat] !== null;
}

/** A value that may come from an older or newer preference file: the factory one if unknown. */
export function validMat(value: unknown): FactoryMat {
	return FACTORY_MATS.includes(value as FactoryMat) ? (value as FactoryMat) : DEFAULT_FACTORY_MAT;
}
