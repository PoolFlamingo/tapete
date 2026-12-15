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
		name: id.toUpperCase(),
		css: `[data-theme="tw-${id}"] {\n  --primary: red;\n}\n@font-face { src: url({{TAPIMG}}f/${"a".repeat(64)}.woff2) format('woff2'); }\n`,
		swatch: "red",
	};
}

// Just enough of the browser: a `<head>` with `<style>` and storage.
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

const css = () => styles.get("tweakcn-themes")?.textContent ?? "";

describe("installed tweakcn themes", () => {
	beforeEach(() => {
		installed = [];
		styles.clear();
		saved.clear();
	});

	it("they join the theme list and their CSS carries the protocol root", async () => {
		installed = [makeTheme("uno")];
		const { useInstalledThemes, THEMES } = await loadModules();
		const builtInCount = THEMES.length;
		await useInstalledThemes.getState().load();
		expect(THEMES.length).toBe(builtInCount + 1);
		expect(THEMES.at(-1)).toEqual({ name: "tw-uno", label: "UNO", swatch: "red" });
		expect(css()).toContain(`url(tapimg://localhost/f/${"a".repeat(64)}.woff2)`);
		expect(css()).not.toContain("{{TAPIMG}}");
	});

	it("one installed up to 4.2 carries the earlier mark", async () => {
		const theme = makeTheme("old");
		installed = [{ ...theme, css: theme.css.replace("{{TAPIMG}}", "{{PBIMG}}") }];
		const { useInstalledThemes } = await loadModules();
		await useInstalledThemes.getState().load();
		expect(css()).toContain(`url(tapimg://localhost/f/${"a".repeat(64)}.woff2)`);
	});

	it("installing and removing neither duplicate nor leave leftovers", async () => {
		const { useInstalledThemes, THEMES } = await loadModules();
		const builtInCount = THEMES.length;
		const s = useInstalledThemes.getState();
		await s.load();
		await s.install("dos");
		await s.install("dos");
		expect(THEMES.filter((t) => t.name === "tw-dos")).toHaveLength(1);
		await useInstalledThemes.getState().remove("tw-dos");
		expect(THEMES.length).toBe(builtInCount);
		expect(css()).toBe("");
		expect(saved.size).toBe(0);
	});

	it("they are remembered to set them before mounting the screen", async () => {
		installed = [makeTheme("tres")];
		const first = await loadModules();
		await first.useInstalledThemes.getState().load();
		styles.clear();

		const after = await loadModules();
		after.prepareInstalledThemes();
		expect(after.THEMES.some((t) => t.name === "tw-tres")).toBe(true);
		expect(css()).toContain('[data-theme="tw-tres"]');
	});

	it("a broken memory does not break startup", async () => {
		saved.set("tapete.temasInstalados", "{no es json");
		const { prepareInstalledThemes, THEMES } = await loadModules();
		const before = THEMES.length;
		expect(() => prepareInstalledThemes()).not.toThrow();
		expect(THEMES.length).toBe(before);
	});
});
