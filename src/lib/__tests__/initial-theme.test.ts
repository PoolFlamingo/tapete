import { beforeEach, describe, expect, it, vi } from "vitest";

// Lo justo del navegador: `<html>` con atributos y clases, y el almacenamiento.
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

describe("el tema antes de montar", () => {
	beforeEach(() => {
		attributes.clear();
		classNames.clear();
		saved.clear();
		systemDark = false;
	});

	it("sin nada guardado, el de fábrica (verde) en oscuro y en mate, y queda guardado", () => {
		applyThemeBeforeMount();
		expect(attributes.get("data-theme")).toBe("nature");
		// El `ThemeProvider` (de solo lectura, con su propio tema de fábrica) lo lee como elegido.
		expect(saved.get("proxybuilder.theme")).toBe("nature");
		expect(classNames.has("dark")).toBe(true);
		expect(attributes.get("data-material")).toBe("matte");
	});

	it("el guardado, en claro y con su superficie", () => {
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

	it("en modo sistema, el del sistema", () => {
		saved.set("proxybuilder.mode", "system");
		systemDark = true;
		applyThemeBeforeMount();
		expect(classNames.has("dark")).toBe(true);
	});

	it("un tema que ya no existe cae al de fábrica; el base va limpio", () => {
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
