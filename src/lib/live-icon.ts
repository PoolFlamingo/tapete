import type { IconColorsHex } from "@/bindings/IconColorsHex";
import { call } from "@/lib/ipc";

/**
 * **El icono de la app en el color del tema** (solo escritorio). Cada vez que
 * cambia el tema (`data-theme`, la clase `dark`, el modo del sistema) se leen
 * los colores del `<Logo>` (`components/logo.tsx`: el primario oscurecido al
 * 80, 55 y 35 % y la carta casi blanca) y se mandan a Rust (`app_icon`), que
 * pinta el icono de la ventana, lo deja en el tema de iconos en Linux y lo
 * guarda para el próximo arranque (`src-tauri/src/icono.rs`).
 */

/** Las mismas mezclas que el degradado y la carta del `<Logo>`. */
const MIXES: Record<keyof IconColorsHex, string> = {
	claro: "color-mix(in oklab, var(--primary) 80%, black)",
	medio: "color-mix(in oklab, var(--primary) 55%, black)",
	oscuro: "color-mix(in oklab, var(--primary) 35%, black)",
	figura: "color-mix(in oklab, var(--primary) 8%, white)",
};

/**
 * Un color CSS cualquiera (`oklch(…)`, `rgb(…)`…) a `#rrggbb`, a través de un
 * lienzo: así vale lo que devuelva `getComputedStyle` en cada motor.
 */
function toHex(css: string, ctx: CanvasRenderingContext2D): string | null {
	ctx.clearRect(0, 0, 1, 1);
	// Un color que el lienzo no entienda deja el de antes: entonces, nada (y no un icono negro).
	ctx.fillStyle = "#010203";
	ctx.fillStyle = css;
	if (ctx.fillStyle === "#010203") return null;
	ctx.fillRect(0, 0, 1, 1);
	const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
	if (!a) return null;
	return `#${[r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

/** Los colores del logo con el tema de ahora, o `null` si no se pueden leer. */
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

/** Empieza a seguir el tema (una vez; lo llama `main.tsx` en el escritorio). */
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
			// Sin icono nuevo no pasa nada; se reintenta en el próximo cambio.
			last = "";
		});
	};
	// Un cambio de tema toca varios atributos seguidos: se espera a que acabe.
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
