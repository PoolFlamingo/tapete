import { beforeEach, describe, expect, it, vi } from "vitest";
import type { InstalledTheme } from "@/bindings/InstalledTheme";

let installed: InstalledTheme[] = [];
vi.mock("@/lib/ipc", () => ({
	call: vi.fn(async (cmd: string, args: { id?: string }) => {
		if (cmd === "themes_installed") return installed;
		if (cmd === "theme_install") return makeTheme(args.id ?? "");
		return null;
	}),
}));
vi.mock("@tauri-apps/api/core", () => ({
	convertFileSrc: (_r: string, scheme: string) => `${scheme}://localhost/`,
}));

function makeTheme(id: string): InstalledTheme {
	return {
		id: `tw-${id}`,
		nombre: id.toUpperCase(),
		css: `[data-theme="tw-${id}"] {\n  --primary: red;\n}\n@font-face { src: url({{PBIMG}}f/${"a".repeat(64)}.woff2) format('woff2'); }\n`,
		muestra: "red",
	};
}

// Lo justo del navegador: un `<head>` con `<style>` y el almacenamiento.
const styles = new Map<string, { id: string; textContent: string }>();
const saved = new Map<string, string>();
vi.stubGlobal("document", {
	getElementById: (id: string) => styles.get(id) ?? null,
	createElement: () => ({ id: "", textContent: "" }),
	head: { appendChild: (e: { id: string; textContent: string }) => styles.set(e.id, e) },
});
vi.stubGlobal("localStorage", {
	getItem: (k: string) => saved.get(k) ?? null,
	setItem: (k: string, v: string) => saved.set(k, v),
	removeItem: (k: string) => saved.delete(k),
});

async function loadModules() {
	vi.resetModules();
	const themes = await import("@/lib/installed-themes");
	const { THEMES } = await import("@/lib/themes");
	return { ...themes, THEMES };
}

const css = () => styles.get("temas-tweakcn")?.textContent ?? "";

describe("temas de tweakcn instalados", () => {
	beforeEach(() => {
		installed = [];
		styles.clear();
		saved.clear();
	});

	it("entran en la lista de temas y su CSS lleva la raíz del protocolo", async () => {
		installed = [makeTheme("uno")];
		const { useInstalledThemes, THEMES } = await loadModules();
		const builtInCount = THEMES.length;
		await useInstalledThemes.getState().cargar();
		expect(THEMES.length).toBe(builtInCount + 1);
		expect(THEMES.at(-1)).toEqual({ name: "tw-uno", label: "UNO", swatch: "red" });
		expect(css()).toContain(`url(pbimg://localhost/f/${"a".repeat(64)}.woff2)`);
		expect(css()).not.toContain("{{PBIMG}}");
	});

	it("instalar y quitar no duplican ni dejan restos", async () => {
		const { useInstalledThemes, THEMES } = await loadModules();
		const builtInCount = THEMES.length;
		const s = useInstalledThemes.getState();
		await s.cargar();
		await s.instalar("dos");
		await s.instalar("dos");
		expect(THEMES.filter((t) => t.name === "tw-dos")).toHaveLength(1);
		await useInstalledThemes.getState().quitar("tw-dos");
		expect(THEMES.length).toBe(builtInCount);
		expect(css()).toBe("");
		expect(saved.size).toBe(0);
	});

	it("se recuerdan para ponerlos antes de montar la pantalla", async () => {
		installed = [makeTheme("tres")];
		const first = await loadModules();
		await first.useInstalledThemes.getState().cargar();
		styles.clear();

		const after = await loadModules();
		after.prepareInstalledThemes();
		expect(after.THEMES.some((t) => t.name === "tw-tres")).toBe(true);
		expect(css()).toContain('[data-theme="tw-tres"]');
	});

	it("un recuerdo roto no rompe el arranque", async () => {
		saved.set("proxybuilder.temasInstalados", "{no es json");
		const { prepareInstalledThemes, THEMES } = await loadModules();
		const before = THEMES.length;
		expect(() => prepareInstalledThemes()).not.toThrow();
		expect(THEMES.length).toBe(before);
	});
});
