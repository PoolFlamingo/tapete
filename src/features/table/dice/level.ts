import type { DiceLevel } from "@/stores/ui-store";

/** Whether there is WebGL2 (without it, the dice go in CSS 3D). Checked once. */
let webgl2: boolean | null = null;
function hasWebGL2(): boolean {
	if (webgl2 === null) {
		try {
			webgl2 = !!document.createElement("canvas").getContext("webgl2");
		} catch {
			webgl2 = false;
		}
	}
	return webgl2;
}

/**
 * The dice level in use: the one from Settings, or the best the machine can
 * handle. The same on the table (`layer.tsx`), in the Settings sample and in the
 * dice dialog (`en-vivo.tsx`).
 */
export function effectiveLevel(
	requested: DiceLevel,
	failed3d: boolean,
): Exclude<DiceLevel, "auto"> {
	if (requested === "auto") return hasWebGL2() && !failed3d ? "3d" : "css";
	if (requested === "3d" && failed3d) return "css";
	return requested;
}
