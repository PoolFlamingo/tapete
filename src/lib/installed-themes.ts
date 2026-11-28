import { create } from "zustand";
import type { InstalledTheme } from "@/bindings/InstalledTheme";
import { protocolRootUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { THEMES } from "@/lib/themes";

/**
 * **Los temas de tweakcn instalados** (`src-tauri/src/temas.rs`). Su CSS va en
 * un `<style>` propio y cada uno entra al final de `THEMES`. Los dos se
 * recuerdan también aquí (`RECUERDO_KEY`) para ponerlos antes de montar la
 * pantalla (`prepararTemasInstalados`, en `main.tsx`): el `ThemeProvider` solo
 * acepta el tema guardado si está en `THEMES`, y sin eso un tema instalado
 * arrancaría con los colores de serie hasta que contestase Rust.
 */
const CACHE_KEY = "proxybuilder.temasInstalados";
const STYLE_ID = "temas-tweakcn";
/** Lo que Rust pone en las URL de las letras en lugar de la raíz del protocolo. */
const BASE = "{{PBIMG}}";

export function isInstalledTheme(name: string): boolean {
	return name.startsWith("tw-");
}

function setCss(css: string) {
	let style = document.getElementById(STYLE_ID);
	if (!style) {
		style = document.createElement("style");
		style.id = STYLE_ID;
		document.head.appendChild(style);
	}
	style.textContent = css;
}

function addToList(themes: InstalledTheme[]) {
	for (let i = THEMES.length - 1; i >= 0; i--) {
		if (isInstalledTheme(THEMES[i].name)) THEMES.splice(i, 1);
	}
	for (const t of themes)
		THEMES.push({ name: t.id as `tw-${string}`, label: t.nombre, swatch: t.muestra });
}

function applyThemes(themes: InstalledTheme[]) {
	const root = protocolRootUrl();
	setCss(themes.map((t) => t.css.split(BASE).join(root)).join("\n"));
	addToList(themes);
}

function remember(themes: InstalledTheme[]) {
	try {
		if (themes.length) localStorage.setItem(CACHE_KEY, JSON.stringify(themes));
		else localStorage.removeItem(CACHE_KEY);
	} catch {
		// Sin almacenamiento: el tema llega igual en cuanto conteste Rust.
	}
}

/** Pone los temas instalados de la última vez. Antes de montar la pantalla. */
export function prepareInstalledThemes() {
	try {
		const raw = localStorage.getItem(CACHE_KEY);
		if (raw) applyThemes(JSON.parse(raw) as InstalledTheme[]);
	} catch {
		// Recuerdo roto: se queda sin ellos hasta que conteste Rust.
	}
}

type State = {
	/** `null` hasta la primera respuesta de Rust. */
	temas: InstalledTheme[] | null;
	cargar: () => Promise<void>;
	/** Rechaza con el error de Rust. */
	instalar: (id: string) => Promise<InstalledTheme>;
	quitar: (id: string) => Promise<void>;
};

export const useInstalledThemes = create<State>((set, get) => {
	const update = (themes: InstalledTheme[]) => {
		applyThemes(themes);
		remember(themes);
		set({ temas: themes });
	};
	return {
		temas: null,
		cargar: async () => {
			try {
				update(await call("themes_installed", {}));
			} catch {
				set({ temas: get().temas ?? [] });
			}
		},
		instalar: async (id) => {
			const t = await call("theme_install", { id });
			update(
				[...(get().temas ?? []).filter((x) => x.id !== t.id), t].sort((a, b) =>
					a.nombre.localeCompare(b.nombre),
				),
			);
			return t;
		},
		quitar: async (id) => {
			await call("theme_remove", { id });
			update((get().temas ?? []).filter((x) => x.id !== id));
		},
	};
});
