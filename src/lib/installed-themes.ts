import "@/lib/storage-keys";
import { create } from "zustand";
import type { InstalledTheme } from "@/bindings/InstalledTheme";
import { protocolRootUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { readUpgraded, upgradeThemes } from "@/lib/stored-prefs";
import { THEMES } from "@/lib/themes";

/**
 * **The installed tweakcn themes** (`src-tauri/src/themes.rs`). Their CSS goes in a `<style>`
 * of its own and each one is appended to the end of `THEMES`. Both are also remembered here
 * (`CACHE_KEY`) to set them before mounting the screen (`prepareInstalledThemes`, in
 * `main.tsx`): the `ThemeProvider` only accepts the saved theme if it is in `THEMES`, and
 * without that an installed theme would start with the stock colours until Rust answered.
 */
const CACHE_KEY = "tapete.temasInstalados";
const STYLE_ID = "tweakcn-themes";
/** What Rust puts in the font URLs instead of the protocol root. */
const BASE = "{{TAPIMG}}";
/** The mark in the themes installed up to 4.2. */
const EARLIER_BASE = "{{PBIMG}}";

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
		THEMES.push({ name: t.id as `tw-${string}`, label: t.name, swatch: t.swatch });
}

function applyThemes(themes: InstalledTheme[]) {
	const root = protocolRootUrl();
	setCss(themes.map((t) => t.css.replaceAll(BASE, root).replaceAll(EARLIER_BASE, root)).join("\n"));
	addToList(themes);
}

function remember(themes: InstalledTheme[]) {
	try {
		if (themes.length) localStorage.setItem(CACHE_KEY, JSON.stringify(themes));
		else localStorage.removeItem(CACHE_KEY);
	} catch {
		// Without storage: the theme arrives anyway as soon as Rust answers.
	}
}

/** Sets the installed themes from last time. Before mounting the screen. */
export function prepareInstalledThemes() {
	try {
		const saved = readUpgraded(CACHE_KEY, upgradeThemes);
		if (saved) applyThemes(saved as InstalledTheme[]);
	} catch {
		// Broken memory: it goes without them until Rust answers.
	}
}

type State = {
	/** `null` until Rust's first answer. */
	themes: InstalledTheme[] | null;
	load: () => Promise<void>;
	/** Rejects with Rust's error. */
	install: (id: string) => Promise<InstalledTheme>;
	remove: (id: string) => Promise<void>;
};

export const useInstalledThemes = create<State>((set, get) => {
	const update = (themes: InstalledTheme[]) => {
		applyThemes(themes);
		remember(themes);
		set({ themes: themes });
	};
	return {
		themes: null,
		load: async () => {
			try {
				update(await call("themes_installed", {}));
			} catch {
				set({ themes: get().themes ?? [] });
			}
		},
		install: async (id) => {
			const t = await call("theme_install", { id });
			update(
				[...(get().themes ?? []).filter((x) => x.id !== t.id), t].sort((a, b) =>
					a.name.localeCompare(b.name),
				),
			);
			return t;
		},
		remove: async (id) => {
			await call("theme_remove", { id });
			update((get().themes ?? []).filter((x) => x.id !== id));
		},
	};
});
