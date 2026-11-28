import { beforeEach, describe, expect, it, vi } from "vitest";

// Just enough of the browser: `<html>` with attributes and classes, and storage.
const attributes = new Map<string, string>();
const classNames = new Set<string>();
const saved = new Map<string, string>();
let systemDark = false;
vi.stubGlobal("document", {
	documentElement: {
		setAttribute: (k: string, v: string) => attributes.set(k, v),
		classList: {
			toggle: (c: string, enabled: boolean) => (enabled ? classNames.add(c) : classNames.delete(c)),
		},
	},
});
vi.stubGlobal("localStorage", {
	getItem: (k: string) => saved.get(k) ?? null,
	setItem: (k: string, v: string) => saved.set(k, v),
});
vi.stubGlobal("window", { matchMedia: () => ({ matches: systemDark }) });

const { applyThemeBeforeMount } = await import("@/lib/initial-theme");

describe("the theme before mounting", () => {
	beforeEach(() => {
		attributes.clear();
		classNames.clear();
		saved.clear();
		systemDark = false;
	});

	it("with nothing saved, the factory one (green) in dark and matte, and it is saved", () => {
		applyThemeBeforeMount();
		expect(attributes.get("data-theme")).toBe("nature");
		// The `ThemeProvider` (read-only, with its own factory theme) reads it as chosen.
		expect(saved.get("proxybuilder.theme")).toBe("nature");
		expect(classNames.has("dark")).toBe(true);
		expect(attributes.get("data-material")).toBe("matte");
	});

	it("the saved one, in light and with its surface", () => {
		saved.set("proxybuilder.theme", "claude");
		saved.set("proxybuilder.mode", "light");
		saved.set("proxybuilder.skin", "hera");
		saved.set("proxybuilder.material", "solid");
		applyThemeBeforeMount();
		expect(attributes.get("data-theme")).toBe("claude");
		expect(classNames.has("dark")).toBe(false);
		expect(attributes.get("data-skin")).toBe("hera");
		expect(attributes.has("data-material")).toBe(false);
	});

	it("in system mode, the system's", () => {
		saved.set("proxybuilder.mode", "system");
		systemDark = true;
		applyThemeBeforeMount();
		expect(classNames.has("dark")).toBe(true);
	});

	it("a theme that no longer exists falls back to the factory one; base goes clean", () => {
		saved.set("proxybuilder.theme", "no-existe");
		applyThemeBeforeMount();
		expect(attributes.get("data-theme")).toBe("nature");
		attributes.clear();
		saved.set("proxybuilder.theme", "base");
		saved.set("proxybuilder.skin", "zeus");
		applyThemeBeforeMount();
		expect(attributes.get("data-theme")).toBe("base");
		expect(attributes.has("data-skin")).toBe(false);
		expect(attributes.has("data-material")).toBe(false);
	});
});
