import type { IconColorsHex } from "@/bindings/IconColorsHex";
import { call } from "@/lib/ipc";

/**
 * **The app icon in the theme's colour** (desktop only). Every time the theme changes
 * (`data-theme`, the `dark` class, the system mode) the `<Logo>` colours are read
 * (`components/logo.tsx`: the primary darkened to 80, 55 and 35 % and the nearly white card)
 * and sent to Rust (`app_icon`), which paints the window icon, puts it in the icon theme and the
 * launchers on Linux, in the shortcuts (`.lnk`) on Windows and in the Dock and the bundle on
 * macOS, and saves it for the next startup (`src-tauri/src/app_icon.rs`).
 */

/** The same mixes as the gradient and the card of the `<Logo>`. */
const MIXES: Record<keyof IconColorsHex, string> = {
	light: "color-mix(in oklab, var(--primary) 80%, black)",
	middle: "color-mix(in oklab, var(--primary) 55%, black)",
	dark: "color-mix(in oklab, var(--primary) 35%, black)",
	shape: "color-mix(in oklab, var(--primary) 8%, white)",
};

/**
 * Any CSS colour (`oklch(…)`, `rgb(…)`…) to `#rrggbb`, through a canvas: that way whatever
 * `getComputedStyle` returns on each engine works.
 */
function toHex(css: string, ctx: CanvasRenderingContext2D): string | null {
	ctx.clearRect(0, 0, 1, 1);
	// A colour the canvas does not understand leaves the previous one: then nothing (and not a
	// black icon).
	ctx.fillStyle = "#010203";
	ctx.fillStyle = css;
	if (ctx.fillStyle === "#010203") return null;
	ctx.fillRect(0, 0, 1, 1);
	const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
	if (!a) return null;
	return `#${[r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

/** The logo colours with the current theme, or `null` if they cannot be read. */
export function themeColors(): IconColorsHex | null {
	const canvas = document.createElement("canvas");
	canvas.width = 1;
	canvas.height = 1;
	const ctx = canvas.getContext("2d", { willReadFrequently: true });
	if (!ctx) return null;
	const sample = document.createElement("span");
	sample.style.display = "none";
	document.body.append(sample);
	try {
		const output: Partial<IconColorsHex> = {};
		for (const [k, mix] of Object.entries(MIXES) as [keyof IconColorsHex, string][]) {
			sample.style.color = "";
			sample.style.color = mix;
			const hex = toHex(getComputedStyle(sample).color, ctx);
			if (!hex) return null;
			output[k] = hex;
		}
		return output as IconColorsHex;
	} finally {
		sample.remove();
	}
}

let started = false;

/** Starts following the theme (once; `main.tsx` calls it on desktop). */
export function startLiveIcon(): void {
	if (started) return;
	started = true;
	let last = "";
	let wait: number | undefined;
	const send = () => {
		const c = themeColors();
		if (!c) return;
		const key = JSON.stringify(c);
		if (key === last) return;
		last = key;
		void call("app_icon", { colors: c }).catch(() => {
			// Without a new icon nothing happens; it retries on the next change.
			last = "";
		});
	};
	// A theme change touches several attributes in a row: wait for it to finish.
	const soon = () => {
		window.clearTimeout(wait);
		wait = window.setTimeout(send, 250);
	};
	new MutationObserver(soon).observe(document.documentElement, {
		attributes: true,
		attributeFilter: ["class", "data-theme", "data-skin", "style"],
	});
	window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", soon);
	soon();
}
