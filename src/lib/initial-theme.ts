import { THEMES, type ThemeName } from "@/lib/themes";

/**
 * **The theme set before mounting the screen.** The `ThemeProvider` puts the theme, dark mode
 * and surface on `<html>` from an effect, which runs after the first paint: until then the
 * page shows the default (light) colours and, with the window already shown, you see a white
 * flash. This does the same thing all at once, at startup.
 *
 * 🛑 The keys and factory values are those of `components/theme-provider.tsx` (read-only,
 * inherited from judlex): if they change there, they change here too. Except the theme:
 * Tapete's factory one is green, like the logo's felt (Pablo, 2026-11-10), and the provider
 * (which ships `amber-minimal`) cannot be touched; so, with no theme chosen, this one is
 * saved before mounting and the provider reads it as a chosen one.
 */
export const DEFAULT_THEME: ThemeName = "nature";

function savePrefs(key: string, value: string) {
	try {
		localStorage.setItem(key, value);
	} catch {
		// Without storage, the provider will set its own.
	}
}

function readStored(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

export function applyThemeBeforeMount() {
	const root = document.documentElement;
	const saved = readStored("proxybuilder.theme");
	// Like the provider: only a theme that is in `THEMES` (the installed ones already got in
	// with `prepareInstalledThemes`).
	const isValid = saved !== null && THEMES.some((t) => t.name === saved);
	const themeEntry = isValid
		? saved
		: THEMES.some((t) => t.name === DEFAULT_THEME)
			? DEFAULT_THEME
			: (THEMES[0]?.name ?? DEFAULT_THEME);
	if (!isValid) savePrefs("proxybuilder.theme", themeEntry);
	const mode = readStored("proxybuilder.mode") || "dark";
	const isDark =
		mode === "system"
			? window.matchMedia?.("(prefers-color-scheme: dark)").matches === true
			: mode === "dark";
	root.setAttribute("data-theme", themeEntry);
	root.classList.toggle("dark", isDark);
	// The surface: the “base” theme goes clean, with no skin, background or material.
	if (themeEntry === "base") return;
	const skin = readStored("proxybuilder.skin") || "none";
	const background = readStored("proxybuilder.bg") || "none";
	const material = readStored("proxybuilder.material") || "matte";
	if (skin !== "none") root.setAttribute("data-skin", skin);
	if (background !== "none") root.setAttribute("data-bg", background);
	if (material !== "solid") root.setAttribute("data-material", material);
}
