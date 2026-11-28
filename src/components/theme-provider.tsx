import { createContext, type ReactNode, useContext, useEffect, useMemo, useState } from "react";
import { type Mode, THEMES, type ThemeName } from "@/lib/themes";

// Default theme on first launch (until the user changes it in Settings): "Amber Minimal"
// in dark, the closest to the gold-on-black of fabricard.net, which is the app's visual
// reference. If it did not exist, it falls back to another available one.
//
// Base is still the «clean» theme for comparison (`limpio = theme === "base"`, further down
// it turns off skin/background/material/shadow).
const DEFAULT_THEME: ThemeName = THEMES.some((t) => t.name === "amber-minimal")
	? "amber-minimal"
	: (THEMES[0]?.name ?? ("twitter" as ThemeName));
const DEFAULT_SCALE = 1;
const DEFAULT_MATERIAL: Material = "matte";

export type Skin = "none" | "zeus" | "hera";
export type Background = "none" | "gradient" | "aurora";
export type Material = "solid" | "glass" | "matte";

const DEFAULT_BLUR = 25; // px
const DEFAULT_NOISE = 0.25; // 0..1
const DEFAULT_SHADOW = 3; // 0..4 (Strong)

type ThemeState = {
	theme: ThemeName;
	mode: Mode;
	resolvedMode: "light" | "dark";
	scale: number;
	skin: Skin;
	bg: Background;
	material: Material;
	blur: number;
	noise: number;
	shadow: number;
	fxSidebar: boolean;
	heraFiligree: boolean;
	smoothScroll: boolean;
	setTheme: (t: ThemeName) => void;
	setMode: (m: Mode) => void;
	setScale: (s: number) => void;
	setSkin: (s: Skin) => void;
	setBg: (b: Background) => void;
	setMaterial: (m: Material) => void;
	setBlur: (n: number) => void;
	setNoise: (n: number) => void;
	setShadow: (n: number) => void;
	setFxSidebar: (b: boolean) => void;
	setHeraFiligree: (b: boolean) => void;
	setSmoothScroll: (b: boolean) => void;
};

const ThemeContext = createContext<ThemeState | null>(null);

const THEME_KEY = "proxybuilder.theme";
const MODE_KEY = "proxybuilder.mode";
const SCALE_KEY = "proxybuilder.scale";
const SKIN_KEY = "proxybuilder.skin";
const BG_KEY = "proxybuilder.bg";
const MATERIAL_KEY = "proxybuilder.material";
const BLUR_KEY = "proxybuilder.blur";
const NOISE_KEY = "proxybuilder.noise";
const SHADOW_KEY = "proxybuilder.shadow";
const FXSIDEBAR_KEY = "proxybuilder.fxSidebar";
const FILIGREE_KEY = "proxybuilder.heraFiligree";
const SMOOTH_KEY = "proxybuilder.smoothScroll";

/**
 * A saved number, or the factory one if nothing is saved or it is not valid.
 *
 * 🛑 `Number(localStorage.getItem(k))` does NOT work for this: with nothing saved it gives
 * `Number(null) === 0`, which is a valid number, and the factory value was never applied (in
 * judlex a one-off migration covered it up).
 */
function storedNumber(key: string, fallback: number, isValid: (n: number) => boolean): number {
	const raw = localStorage.getItem(key);
	if (raw === null || raw.trim() === "") return fallback;
	const n = Number(raw);
	return Number.isFinite(n) && isValid(n) ? n : fallback;
}

function prefersDark() {
	return typeof window !== "undefined" && window.matchMedia("(prefers-color-scheme: dark)").matches;
}

export function ThemeProvider({ children }: { children: ReactNode }) {
	const [theme, setThemeState] = useState<ThemeName>(() => {
		const stored = localStorage.getItem(THEME_KEY) as ThemeName | null;
		return stored && THEMES.some((t) => t.name === stored) ? stored : DEFAULT_THEME;
	});
	const [mode, setModeState] = useState<Mode>(
		() => (localStorage.getItem(MODE_KEY) as Mode) || "dark",
	);
	const [scale, setScaleState] = useState<number>(() =>
		storedNumber(SCALE_KEY, DEFAULT_SCALE, (s) => s > 0),
	);
	const [skin, setSkinState] = useState<Skin>(
		() => (localStorage.getItem(SKIN_KEY) as Skin) || "none",
	);
	const [bg, setBgState] = useState<Background>(
		() => (localStorage.getItem(BG_KEY) as Background) || "none",
	);
	const [material, setMaterialState] = useState<Material>(
		() => (localStorage.getItem(MATERIAL_KEY) as Material) || DEFAULT_MATERIAL,
	);
	const [blur, setBlurState] = useState<number>(() =>
		storedNumber(BLUR_KEY, DEFAULT_BLUR, (n) => n >= 0),
	);
	const [noise, setNoiseState] = useState<number>(() =>
		storedNumber(NOISE_KEY, DEFAULT_NOISE, (n) => n >= 0),
	);
	const [shadow, setShadowState] = useState<number>(() =>
		storedNumber(SHADOW_KEY, DEFAULT_SHADOW, (n) => n >= 0 && n <= 4),
	);
	const [fxSidebar, setFxSidebarState] = useState<boolean>(
		() => localStorage.getItem(FXSIDEBAR_KEY) === "1",
	);
	const [heraFiligree, setHeraFiligreeState] = useState<boolean>(
		() => localStorage.getItem(FILIGREE_KEY) === "1",
	);
	// Smooth scroll (SmoothScroll from base/web, not Lenis): on by default.
	const [smoothScroll, setSmoothScrollState] = useState<boolean>(
		() => localStorage.getItem(SMOOTH_KEY) !== "0",
	);
	const [systemDark, setSystemDark] = useState(prefersDark);

	// Track OS appearance changes when mode === "system".
	useEffect(() => {
		const mq = window.matchMedia("(prefers-color-scheme: dark)");
		const onChange = () => setSystemDark(mq.matches);
		mq.addEventListener("change", onChange);
		return () => mq.removeEventListener("change", onChange);
	}, []);

	const resolvedMode: "light" | "dark" = mode === "system" ? (systemDark ? "dark" : "light") : mode;

	// Apply theme + appearance to <html>.
	useEffect(() => {
		const root = document.documentElement;
		root.setAttribute("data-theme", theme);
		root.classList.toggle("dark", resolvedMode === "dark");
	}, [theme, resolvedMode]);

	// Global interface scale.
	//
	// NEVER with `zoom`: in WKWebView it breaks `position: fixed` and throws off Radix's
	// position calculation (which measures with getBoundingClientRect). The result was
	// off-centre modals, the overlay not covering the screen and dropdowns landing far from
	// their field. With the root font size everything scales the same (Tailwind works in rem)
	// and the geometry stays correct. MacUp did not catch it because it does not use dialogs.
	useEffect(() => {
		const root = document.documentElement;
		(root.style as CSSStyleDeclaration & { zoom?: string }).removeProperty("zoom");
		root.style.fontSize = scale === 1 ? "" : `${Math.round(scale * 100)}%`;
	}, [scale]);

	/**
	 * 🛑 The **Base** theme is painted CLEAN: no skin, no background, no material and no
	 * effects.
	 *
	 * It is not a style whim, it is what makes it useful as a reference. Base is shadcn's
	 * default theme straight out of the box, and it is on the list precisely so you can compare:
	 * when something looks odd in a colour theme, you switch to Base and know whether the
	 * problem is the theme or the component. With Hera's glass on top, or an aurora background,
	 * that comparison is worthless.
	 *
	 * What the user had chosen is NOT erased: it is saved all the same and comes back as soon as
	 * they pick another theme. Here it just stops being applied.
	 */
	const clean = theme === "base";

	// Apply surface skin (Zeus / Hera) to <html>.
	useEffect(() => {
		const root = document.documentElement;
		if (clean || skin === "none") root.removeAttribute("data-skin");
		else root.setAttribute("data-skin", skin);
	}, [skin, clean]);

	// Apply background + card material options to <html>.
	useEffect(() => {
		const root = document.documentElement;
		if (clean || bg === "none") root.removeAttribute("data-bg");
		else root.setAttribute("data-bg", bg);
	}, [bg, clean]);

	useEffect(() => {
		const root = document.documentElement;
		if (clean || material === "solid") root.removeAttribute("data-material");
		else root.setAttribute("data-material", material);
	}, [material, clean]);

	// Blur strength + noise opacity as CSS vars (driven by the sliders).
	useEffect(() => {
		const s = document.documentElement.style;
		s.setProperty("--macup-blur", `${blur}px`);
		s.setProperty("--macup-noise", String(noise));
	}, [blur, noise]);

	// Shadow level (0..4) as a CSS var so every surface (incl. skins) reacts.
	useEffect(() => {
		const SHADOWS = [
			"none",
			"0 1px 2px rgba(0,0,0,.10), 0 1px 3px rgba(0,0,0,.08)",
			"0 4px 10px -2px rgba(0,0,0,.16), 0 2px 4px -2px rgba(0,0,0,.12)",
			"0 12px 26px -6px rgba(0,0,0,.30), 0 4px 8px -4px rgba(0,0,0,.18)",
			"0 22px 48px -10px rgba(0,0,0,.45), 0 8px 18px -8px rgba(0,0,0,.30)",
		];
		document.documentElement.style.setProperty(
			"--macup-shadow",
			clean ? "none" : (SHADOWS[shadow] ?? SHADOWS[2]),
		);
	}, [shadow, clean]);

	// Extend card effects (glass/matte) to the sidebar + header when enabled.
	useEffect(() => {
		const root = document.documentElement;
		if (fxSidebar && !clean) root.setAttribute("data-fx-sidebar", "1");
		else root.removeAttribute("data-fx-sidebar");
	}, [fxSidebar, clean]);

	// Filigree (fine hairlines) over the Hera skin when enabled.
	useEffect(() => {
		const root = document.documentElement;
		if (heraFiligree && !clean) root.setAttribute("data-hera-filigree", "1");
		else root.removeAttribute("data-hera-filigree");
	}, [heraFiligree, clean]);

	const value = useMemo<ThemeState>(
		() => ({
			theme,
			mode,
			resolvedMode,
			scale,
			skin,
			bg,
			material,
			blur,
			noise,
			shadow,
			fxSidebar,
			heraFiligree,
			smoothScroll,
			setTheme: (t) => {
				setThemeState(t);
				localStorage.setItem(THEME_KEY, t);
			},
			setMode: (m) => {
				setModeState(m);
				localStorage.setItem(MODE_KEY, m);
			},
			setScale: (s) => {
				setScaleState(s);
				localStorage.setItem(SCALE_KEY, String(s));
			},
			setSkin: (s) => {
				setSkinState(s);
				localStorage.setItem(SKIN_KEY, s);
			},
			setBg: (b) => {
				setBgState(b);
				localStorage.setItem(BG_KEY, b);
			},
			setMaterial: (m) => {
				setMaterialState(m);
				localStorage.setItem(MATERIAL_KEY, m);
			},
			setBlur: (n) => {
				setBlurState(n);
				localStorage.setItem(BLUR_KEY, String(n));
			},
			setNoise: (n) => {
				setNoiseState(n);
				localStorage.setItem(NOISE_KEY, String(n));
			},
			setShadow: (n) => {
				setShadowState(n);
				localStorage.setItem(SHADOW_KEY, String(n));
			},
			setFxSidebar: (b) => {
				setFxSidebarState(b);
				localStorage.setItem(FXSIDEBAR_KEY, b ? "1" : "0");
			},
			setHeraFiligree: (b) => {
				setHeraFiligreeState(b);
				localStorage.setItem(FILIGREE_KEY, b ? "1" : "0");
			},
			setSmoothScroll: (b) => {
				setSmoothScrollState(b);
				localStorage.setItem(SMOOTH_KEY, b ? "1" : "0");
			},
		}),
		[
			theme,
			mode,
			resolvedMode,
			scale,
			skin,
			bg,
			material,
			blur,
			noise,
			shadow,
			fxSidebar,
			heraFiligree,
			smoothScroll,
		],
	);

	return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme() {
	const ctx = useContext(ThemeContext);
	if (!ctx) throw new Error("useTheme must be used within ThemeProvider");
	return ctx;
}
