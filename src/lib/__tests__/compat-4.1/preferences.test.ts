/**
 * **Preferences saved by Tapete 4.1.1 are still read.** `preferences.json` is what its
 * `localStorage` held (`lib/storage-keys.ts` moves the keys; the names and values inside changed too). Each expectation
 * accepts the name the value had then or the one it has now, so this file does not change when
 * they do.
 */
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";

const saved: Record<string, string> = JSON.parse(
	readFileSync(new URL("./preferences.json", import.meta.url), "utf8"),
);

// biome-ignore lint/suspicious/noExplicitAny: the shape changes between versions.
type Loose = any;

/** The member under whichever of these names it has now. */
function at(o: Loose, ...names: string[]): Loose {
	for (const n of names) if (o != null && n in o) return o[n];
	return undefined;
}

/** Stored values that have a new name: either is the same choice. */
function either(value: unknown, ...names: string[]) {
	expect(names).toContain(value);
}

function fakeStorage() {
	const data = new Map(Object.entries(saved));
	return {
		get length() {
			return data.size;
		},
		key: (i: number) => [...data.keys()][i] ?? null,
		getItem: (k: string) => data.get(k) ?? null,
		setItem: (k: string, v: string) => void data.set(k, v),
		removeItem: (k: string) => void data.delete(k),
	};
}

async function load<T>(module: () => Promise<T>): Promise<T> {
	vi.resetModules();
	vi.stubGlobal("localStorage", fakeStorage());
	return await module();
}

afterEach(() => {
	vi.unstubAllGlobals();
});

describe("preferences saved by 4.1.1", () => {
	it("screen and table settings", async () => {
		const { useUi } = await load(() => import("@/stores/ui-store"));
		const s: Loose = useUi.getState();
		expect(s.lang).toBe("ja");
		expect(s.imagePolicy).toBe("highresOnly");
		expect(s.addTokens).toBe(true);
		expect(at(s, "calidadVista", "previewQuality")).toBe(244);
		expect(at(s, "pedirConfirmacionAlCargar", "confirmOnLoad")).toBe(false);
		expect(s.zoom).toBe(1.5);
		expect(at(s, "infoCarta", "cardInfo")).toBe(true);
		expect(at(s, "actualizarSola", "autoUpdate")).toBe(false);
		expect(at(s, "disenarCopias", "designCopies")).toBe(true);
		const seen: string[] = at(s, "tutorialesVistos", "seenTutorials");
		expect(seen).toHaveLength(5);
		expect(seen[0]).toBe("deck");
		either(seen[1], "biblioteca", "library");
		either(seen[2], "buscar", "search");
		either(seen[3], "disenar", "design");
		either(seen[4], "mesa", "table");

		const t: Loose = at(s, "mesa", "table");
		expect(at(t, "tamanoCartas", "cardSize")).toBe(135);
		expect(at(t, "calidad", "quality")).toBe(488);
		expect(at(t, "vistaGrande", "largeView")).toBe(410);
		expect(at(t, "panelEstado", "statusPanel")).toBe(false);
		expect(at(t, "reducirAnimaciones", "reduceMotion")).toBe(true);
		expect(at(t, "sombras", "shadows")).toBe(false);
		expect(at(t, "efecto3d", "effect3d")).toBe(true);
		either(at(t, "intensidad3d", "intensity3d"), "extrema", "extreme");
		expect(t.fps).toBe(true);
		expect(at(t, "dados", "dice")).toBe("2d");
		expect(at(t, "volumen", "volume")).toBe(17);
		expect(at(t, "sonidoDados", "diceSounds")).toBe(false);
		expect(at(t, "sonidoCartas", "cardSounds")).toBe(false);
		expect(at(t, "sonidoTurno", "turnSounds")).toBe(false);
		expect(at(t, "sonidoChat", "chatSounds")).toBe(false);
		expect(at(t, "efectosRepeticion", "replayEffects")).toBe(false);
		either(t.sparring, "despiadado", "ruthless");
		expect(at(t, "sparringVisto", "sparringSeen")).toBe(true);
		expect(at(t, "clicSostenido", "holdToOpenMenu")).toBe(true);
		expect(at(t, "ofrecerBono", "offerBonus")).toBe(false);
		expect(at(t, "fantasma", "ghost")).toBe(false);
		expect(at(t, "rivalesFantasma", "ghostOpponents")).toBe(4);
		expect(at(t, "movimientoEnVivo", "liveMovement")).toBe(false);
		expect(at(t, "seguirTurnoLocal", "followTurnLocal")).toBe(false);
		expect(at(t, "seguirTurnoEscritorio", "followTurnDesktop")).toBe(true);
		expect(at(t, "barraOculta", "barHidden")).toBe(true);
		expect(at(t, "ruletaEmpieza", "startingRoulette")).toBe(false);
		expect(t.trackers).toEqual(["energy", "mana-W"]);
		// What the person typed is never translated.
		expect(at(t, "contadoresPropios", "customCounters")).toEqual(["tipo", "mi contador"]);
		expect(at(t, "contadoresFavoritos", "favoriteCounters")).toEqual(["charge", "mesa"]);

		const layouts: Loose = at(t, "disposicion", "boardLayouts");
		const expected: [string, string[], string[], number, boolean][] = [
			["1", ["unico", "single"], ["arriba", "top"], 0.5, false],
			["2", ["dividido", "split"], ["derecha", "right"], 0.3, true],
			["3", ["foco", "focus"], ["abajo", "bottom"], 0.4, false],
			["4", ["rejilla", "grid"], ["abajo", "bottom"], 0.6, true],
			["6", ["equipos", "teams"], ["arriba", "top"], 0.8, false],
		];
		for (const [n, mode, strip, ratio, vertical] of expected) {
			either(at(layouts[n], "modo", "mode"), ...mode);
			either(at(layouts[n], "tira", "strip"), ...strip);
			expect(at(layouts[n], "proporcion", "ratio")).toBe(ratio);
			expect(layouts[n].vertical).toBe(vertical);
		}
	});

	it("library and play preferences", async () => {
		const m = await load(() => import("@/features/library/preferences"));
		const library: Loose = m.useLibraryPrefs.getState();
		either(at(library, "vista", "view"), "lista", "list");
		either(at(library, "orden", "sort"), "coste", "cost");
		expect(at(library, "ascendente", "ascending")).toBe(true);
		either(at(library, "agrupar", "groupBy"), "etiqueta", "tag");
		expect(at(library, "tamano", "size")).toBe("l");
		expect(at(library, "lateral", "sidebar")).toBe(false);
		expect(at(library, "favoritosArriba", "favoritesFirst")).toBe(false);
		const play: Loose = m.usePlayPrefs.getState();
		either(at(play, "vista", "view"), "cuadricula", "grid");
		either(at(play, "orden", "sort"), "abierto", "opened");
		either(at(play, "agrupar", "groupBy"), "clase", "kind");
		expect(at(play, "tamano", "size")).toBe("s");
	});

	it("installed themes, before Rust answers", async () => {
		const css: string[] = [];
		vi.stubGlobal("document", {
			getElementById: () => null,
			createElement: () => ({
				set textContent(v: string) {
					css.push(v);
				},
			}),
			head: { appendChild: () => undefined },
		});
		vi.stubGlobal("window", {});
		const m = await load(() => import("@/lib/installed-themes"));
		vi.stubGlobal("navigator", { userAgent: "node" });
		m.prepareInstalledThemes();
		const { THEMES } = await import("@/lib/themes");
		const added = THEMES.find((t) => t.name === ("tw-abc" as Loose));
		expect(added?.label).toBe("Bosque");
		expect(added?.swatch).toBe("#00ff00");
		expect(css.join("")).toContain("--a:1");
	});

	it("the name you play with", async () => {
		const m = await load(() => import("@/features/table/name"));
		const s: Loose = m.useName.getState();
		expect(at(s, "nombre", "name")).toBe("Pablo");
	});
});
