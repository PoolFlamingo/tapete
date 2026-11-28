import { Picker } from "emoji-mart";
import { useEffect, useRef } from "react";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { pickerLanguage, pickerTranslation } from "./language";

/**
 * **El selector de EmojiMart**, en su propio trozo: solo se carga la primera
 * vez que se pulsa el botón (`boton-emoji.tsx` lo pide con `lazy`).
 *
 * 🛑 Nada de internet (la CSP solo deja `ipc:`, y la vista web no sale fuera):
 * - los datos, del paquete (`@emoji-mart/data`, juego 15 nativo);
 * - la traducción, del paquete y **siempre** (sin ella la pide a la CDN);
 * - el juego `native`: los emoji los pinta la letra del sistema, la misma que
 *   pinta el chat, así que se ve en el selector lo mismo que saldrá en el
 *   mensaje. Los otros juegos (google…) bajan sus imágenes de jsdelivr.
 *
 * Se usa el `Picker` de `emoji-mart` directamente (un elemento con su propia
 * sombra) y no `@emoji-mart/react`, que pide React ≤ 18 y solo hace esto mismo.
 */

let data: Promise<unknown> | null = null;
function nativeData(): Promise<unknown> {
	data ??= import("@emoji-mart/data/sets/15/native.json").then((m) => m.default);
	return data;
}

/** Un color CSS cualquiera (oklch incluido) como «r, g, b», lo que pide emoji-mart. */
function rgb(color: string): [number, number, number] | null {
	const canvas = document.createElement("canvas");
	canvas.width = 1;
	canvas.height = 1;
	const ctx = canvas.getContext("2d", { willReadFrequently: true });
	if (!ctx) return null;
	ctx.fillStyle = "#000";
	ctx.fillStyle = color;
	ctx.fillRect(0, 0, 1, 1);
	const [r = 0, g = 0, b = 0] = ctx.getImageData(0, 0, 1, 1).data;
	return [r, g, b];
}

/** Los colores del tema que se ve ahora, leídos de los tokens de la app. */
function themeColors(): { variables: Record<string, string>; oscuro: boolean } {
	const probe = document.createElement("div");
	probe.style.display = "none";
	document.body.appendChild(probe);
	const readToken = (token: string) => {
		probe.style.color = `var(${token})`;
		return rgb(getComputedStyle(probe).color);
	};
	const background = readToken("--popover");
	const text = readToken("--popover-foreground");
	const accent = readToken("--primary");
	const field = readToken("--muted");
	const root = getComputedStyle(document.documentElement);
	probe.remove();
	const v: Record<string, string> = {
		"--font-family": root.getPropertyValue("--font-sans").trim() || "sans-serif",
		"--border-radius": root.getPropertyValue("--radius").trim() || "14px",
		"--shadow": "none",
	};
	const triple = (c: [number, number, number] | null) => (c ? c.join(", ") : null);
	for (const [name, c] of [
		["--rgb-background", background],
		["--rgb-color", text],
		["--rgb-accent", accent],
		["--rgb-input", field],
	] as const) {
		const t = triple(c);
		if (t) v[name] = t;
	}
	if (text) v["--color-border"] = `rgba(${text.join(", ")}, .1)`;
	if (text) v["--color-border-over"] = `rgba(${text.join(", ")}, .2)`;
	// Claro u oscuro por el brillo del fondo, no por el modo: los temas mandan.
	const dark = background
		? 0.2126 * background[0] + 0.7152 * background[1] + 0.0722 * background[2] < 128
		: true;
	return { variables: v, oscuro: dark };
}

export default function EmojiPicker({
	alElegir: onPick,
	ancho: width,
}: {
	alElegir: (emoji: string) => void;
	/** `"lleno"`: el ancho del contenedor (la hoja del móvil); si no, el suyo. */
	ancho?: "lleno";
}) {
	const { lang } = useLang();
	const bounds = useRef<HTMLDivElement>(null);
	// El último callback, sin volver a montar el selector cuando cambia.
	const choose = useRef(onPick);
	choose.current = onPick;

	useEffect(() => {
		let live = true;
		let el: HTMLElement | null = null;
		const language = pickerLanguage(lang);
		void Promise.all([nativeData(), pickerTranslation(language)]).then(([data, i18n]) => {
			if (!live || !bounds.current) return;
			const { variables, oscuro: dark } = themeColors();
			el = new Picker({
				data,
				i18n,
				locale: language,
				set: "native",
				theme: dark ? "dark" : "light",
				previewPosition: "none",
				skinTonePosition: "search",
				navPosition: "top",
				autoFocus: false,
				dynamicWidth: width === "lleno",
				onEmojiSelect: (e: { native?: string }) => {
					if (e.native) choose.current(e.native);
				},
			}) as unknown as HTMLElement;
			for (const [k, v] of Object.entries(variables)) el.style.setProperty(k, v);
			if (width === "lleno") {
				el.style.width = "100%";
				// En la hoja del móvil, lo que deja la hoja (`Hoja`: como mucho 85 dvh)
				// menos su cabecera (3 rem) y el relleno: de lado solo hay ~411 dp y con
				// 435 px se anidaban dos scrolls.
				el.style.height = "min(435px, calc(85dvh - 4.25rem))";
			}
			bounds.current.appendChild(el);
		});
		return () => {
			live = false;
			el?.remove();
		};
	}, [lang, width]);

	return (
		<div
			ref={bounds}
			className={cn("flex w-full justify-center", width !== "lleno" && "min-h-[435px]")}
		/>
	);
}
