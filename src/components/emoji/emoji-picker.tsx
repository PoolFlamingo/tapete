import { Picker } from "emoji-mart";
import { useEffect, useRef } from "react";
import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";
import { pickerLanguage, pickerTranslation } from "./language";

/**
 * **The EmojiMart picker**, in its own chunk: it is only loaded the first time the button
 * is pressed (`emoji-button.tsx` requests it with `lazy`).
 *
 * 🛑 No internet at all (the CSP only allows `ipc:`, and the webview does not go outside):
 * - the data, from the package (`@emoji-mart/data`, native set 15);
 * - the translation, from the package and **always** (without it, it asks the CDN);
 * - the `native` set: the emoji are drawn by the system font, the same one that draws the
 *   chat, so what you see in the picker is what will appear in the message. The other sets
 *   (google…) download their images from jsdelivr.
 *
 * `emoji-mart`'s `Picker` is used directly (an element with its own shadow root) and not
 * `@emoji-mart/react`, which requires React ≤ 18 and only does this very thing.
 */

let data: Promise<unknown> | null = null;
function nativeData(): Promise<unknown> {
	data ??= import("@emoji-mart/data/sets/15/native.json").then((m) => m.default);
	return data;
}

/** Any CSS colour (oklch included) as “r, g, b”, which is what emoji-mart asks for. */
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

/** The colours of the theme on screen right now, read from the app's tokens. */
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
	// Light or dark by the background's brightness, not by the mode: themes rule.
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
	/** `"lleno"`: the container's width (the phone sheet); otherwise, its own. */
	ancho?: "lleno";
}) {
	const { lang } = useLang();
	const bounds = useRef<HTMLDivElement>(null);
	// The latest callback, without remounting the picker when it changes.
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
				// In the phone sheet, whatever the sheet leaves (`Sheet`: at most 85 dvh) minus its
				// header (3 rem) and the padding: in landscape there are only ~411 dp and with 435 px
				// two scrolls ended up nested.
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
