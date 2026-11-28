import { THEMES, type ThemeName } from "@/lib/themes";

/**
 * **El tema puesto antes de montar la pantalla.** El `ThemeProvider` pone el
 * tema, el modo oscuro y la superficie en `<html>` desde un efecto, que va
 * después del primer pintado: hasta entonces la página sale con los colores
 * por defecto (claros) y, con la ventana ya enseñada, se ve un destello
 * blanco. Esto hace lo mismo de una vez, al arrancar.
 *
 * 🛑 Las claves y los valores de fábrica son los de
 * `components/theme-provider.tsx` (de solo lectura, heredado de judlex): si
 * cambian allí, aquí también. Salvo el tema: el de fábrica de Tapete es verde,
 * como el paño del logo (Pablo, 10/11/2026), y el provider (que trae
 * `amber-minimal`) no se puede tocar; así que, sin tema elegido, se deja
 * guardado este antes de montar y el provider lo lee como uno elegido.
 */
export const DEFAULT_THEME: ThemeName = "nature";

function savePrefs(key: string, value: string) {
	try {
		localStorage.setItem(key, value);
	} catch {
		// Sin almacenamiento, el provider pondrá el suyo.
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
	// Como el provider: solo un tema que esté en `THEMES` (los instalados ya
	// entraron con `prepararTemasInstalados`).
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
	// La superficie: el tema «base» va limpio, sin skin, fondo ni material.
	if (themeEntry === "base") return;
	const skin = readStored("proxybuilder.skin") || "none";
	const background = readStored("proxybuilder.bg") || "none";
	const material = readStored("proxybuilder.material") || "matte";
	if (skin !== "none") root.setAttribute("data-skin", skin);
	if (background !== "none") root.setAttribute("data-bg", background);
	if (material !== "solid") root.setAttribute("data-material", material);
}
