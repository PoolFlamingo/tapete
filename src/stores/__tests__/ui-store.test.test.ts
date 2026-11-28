import { afterEach, describe, expect, it, vi } from "vitest";

const STORAGE_KEY = "proxybuilder.preferencias";

/** A fake localStorage (there is none in node). */
function fakeStorage(initial: Record<string, string> = {}, breaks = false) {
	const data = new Map(Object.entries(initial));
	return {
		datos: data,
		getItem: (k: string) => {
			if (breaks) throw new Error("bloqueado");
			return data.get(k) ?? null;
		},
		setItem: (k: string, v: string) => {
			if (breaks) throw new Error("bloqueado");
			data.set(k, v);
		},
	};
}

async function store(ls?: ReturnType<typeof fakeStorage>) {
	vi.resetModules();
	if (ls) vi.stubGlobal("localStorage", ls);
	return await import("@/stores/ui-store");
}

describe("screen store", () => {
	afterEach(() => vi.unstubAllGlobals());

	it("without storage it starts with the factory preferences", async () => {
		const { useUi } = await store();
		const s = useUi.getState();
		expect(s.lang).toBe("en");
		expect(s.zoom).toBe(0.8);
		expect(s.calidadVista).toBe(488);
		expect(s.pedirConfirmacionAlCargar).toBe(true);
		expect(s.vista).toBe("deck");
		expect(s.seleccion).toEqual([]);
	});

	it("reads what is saved and fills in what is missing with the factory values", async () => {
		const ls = fakeStorage({ [STORAGE_KEY]: JSON.stringify({ lang: "es", zoom: 1.2 }) });
		const { useUi } = await store(ls);
		expect(useUi.getState().lang).toBe("es");
		expect(useUi.getState().zoom).toBe(1.2);
		expect(useUi.getState().imagePolicy).toBe("withImage");
	});

	it("a broken JSON does not prevent startup", async () => {
		const { useUi } = await store(fakeStorage({ [STORAGE_KEY]: "{roto" }));
		expect(useUi.getState().lang).toBe("en");
	});

	it("a blocked storage breaks neither reading nor saving", async () => {
		const { useUi } = await store(fakeStorage({}, true));
		expect(() => useUi.getState().setZoom(1)).not.toThrow();
		expect(useUi.getState().zoom).toBe(1);
	});

	it("the zoom is clamped and rounded to hundredths, and is remembered", async () => {
		const ls = fakeStorage();
		const { useUi, ZOOM_MAX, ZOOM_MIN } = await store(ls);
		const s = useUi.getState;
		s().setZoom(10);
		expect(s().zoom).toBe(ZOOM_MAX);
		s().setZoom(0.01);
		expect(s().zoom).toBe(ZOOM_MIN);
		s().setZoom(1.23456);
		expect(s().zoom).toBe(1.23);
		expect(JSON.parse(ls.datos.get(STORAGE_KEY) ?? "{}").zoom).toBe(1.23);
	});

	it("only preferences are saved, not the selection or the dialogs", async () => {
		const ls = fakeStorage();
		const { useUi } = await store(ls);
		useUi.getState().seleccionar(["a"]);
		useUi.getState().abrir({ tipo: "sets" });
		useUi.getState().setPreferencia("addTokens", true);
		const saved = JSON.parse(ls.datos.get(STORAGE_KEY) ?? "{}");
		expect(saved.addTokens).toBe(true);
		expect(Object.keys(saved).sort()).toEqual(
			[
				"actualizarSola",
				"addTokens",
				"calidadVista",
				"disenarCopias",
				"imagePolicy",
				"infoCarta",
				"lang",
				"mesa",
				"pedirConfirmacionAlCargar",
				"tutorialesVistos",
				"zoom",
			].sort(),
		);
	});

	it("opening a tutorial records it as seen (once) and is remembered; the open one is not", async () => {
		const ls = fakeStorage();
		const { useUi } = await store(ls);
		const s = useUi.getState;
		expect(s().tutorialesVistos).toEqual([]);
		s().abrirTutorial("disenar");
		expect(s().tutorial).toBe("disenar");
		s().abrirTutorial(null);
		s().abrirTutorial("disenar");
		s().abrirTutorial(null);
		expect(s().tutorial).toBeNull();
		const saved = JSON.parse(ls.datos.get(STORAGE_KEY) ?? "{}");
		expect(saved.tutorialesVistos).toEqual(["disenar"]);
		expect(saved.tutorial).toBeUndefined();
	});

	it("the table settings are remembered and completed with the factory ones", async () => {
		const ls = fakeStorage({ [STORAGE_KEY]: JSON.stringify({ mesa: { tamanoCartas: 150 } }) });
		const { useUi, DEFAULT_TABLE_PREFS } = await store(ls);
		expect(useUi.getState().mesa).toEqual({ ...DEFAULT_TABLE_PREFS, tamanoCartas: 150 });
		useUi.getState().setMesa({ sombras: false });
		const saved = JSON.parse(ls.datos.get(STORAGE_KEY) ?? "{}");
		expect(saved.mesa.sombras).toBe(false);
		expect(saved.mesa.tamanoCartas).toBe(150);
	});

	it("with a finger, shadows are off and dice in CSS 3D by default, except what the person chose", async () => {
		const { defaultTablePrefs, DEFAULT_TABLE_PREFS } = await store();
		expect(defaultTablePrefs(false)).toBe(DEFAULT_TABLE_PREFS);
		const touchPrefs = defaultTablePrefs(true);
		expect(touchPrefs.sombras).toBe(false);
		expect(touchPrefs.dados).toBe("css");
		expect(touchPrefs.calidad).toBe(244);
		expect({ ...touchPrefs, sombras: true, dados: "auto" }).toEqual(DEFAULT_TABLE_PREFS);
		// On the test machine (no screen) nothing is touched with a finger.
		const { useUi } = await store(fakeStorage());
		expect(useUi.getState().mesa.sombras).toBe(true);
	});

	it("the card info is remembered", async () => {
		const ls = fakeStorage();
		const { useUi } = await store(ls);
		useUi.getState().setInfoCarta(true);
		expect(JSON.parse(ls.datos.get(STORAGE_KEY) ?? "{}").infoCarta).toBe(true);
	});

	it("selecting without an anchor keeps the previous one; with null it removes it", async () => {
		const { useUi } = await store();
		const s = useUi.getState;
		s().seleccionar(["a"], "a");
		s().seleccionar(["a", "b"]);
		expect(s().ancla).toBe("a");
		expect(s().seleccion).toEqual(["a", "b"]);
		s().seleccionar([], null);
		expect(s().ancla).toBeNull();
	});

	it("designing a card switches to the «Design» view; dropping it does not change the view", async () => {
		const { useUi } = await store();
		const s = useUi.getState;
		s().disenar("c1");
		expect(s().vista).toBe("disenar");
		expect(s().disenando).toBe("c1");
		s().setVista("biblioteca");
		s().disenar(null);
		expect(s().vista).toBe("biblioteca");
		expect(s().disenando).toBeNull();
	});

	it("opening and announcing store the dialog and the last action", async () => {
		const { useUi } = await store();
		useUi.getState().abrir({ tipo: "editar", id: "x" });
		expect(useUi.getState().dialogo).toEqual({ tipo: "editar", id: "x" });
		useUi.getState().abrir(null);
		expect(useUi.getState().dialogo).toBeNull();
		useUi.getState().anunciar("PDF guardado");
		expect(useUi.getState().ultimaAccion).toBe("PDF guardado");
	});
});
