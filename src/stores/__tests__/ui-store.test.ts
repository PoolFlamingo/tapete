import { afterEach, describe, expect, it, vi } from "vitest";

const STORAGE_KEY = "tapete.preferencias";

/** A fake localStorage (there is none in node). */
function fakeStorage(initial: Record<string, string> = {}, breaks = false) {
	const data = new Map(Object.entries(initial));
	return {
		data: data,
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
		expect(s.previewQuality).toBe(488);
		expect(s.confirmOnLoad).toBe(true);
		expect(s.view).toBe("library");
		expect(s.selection).toEqual([]);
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
		expect(JSON.parse(ls.data.get(STORAGE_KEY) ?? "{}").zoom).toBe(1.23);
	});

	it("only preferences are saved, not the selection or the dialogs", async () => {
		const ls = fakeStorage();
		const { useUi } = await store(ls);
		useUi.getState().select(["to"]);
		useUi.getState().open({ kind: "sets" });
		useUi.getState().setPreference("addTokens", true);
		const saved = JSON.parse(ls.data.get(STORAGE_KEY) ?? "{}");
		expect(saved.addTokens).toBe(true);
		expect(Object.keys(saved).sort()).toEqual(
			[
				"autoUpdate",
				"addTokens",
				"previewQuality",
				"designCopies",
				"imagePolicy",
				"cardInfo",
				"closeToTray",
				"lang",
				"table",
				"confirmOnLoad",
				"seenTutorials",
				"zoom",
			].sort(),
		);
	});

	it("opening a tutorial records it as seen (once) and is remembered; the open one is not", async () => {
		const ls = fakeStorage();
		const { useUi } = await store(ls);
		const s = useUi.getState;
		expect(s().seenTutorials).toEqual([]);
		s().openTutorial("design");
		expect(s().tutorial).toBe("design");
		s().openTutorial(null);
		s().openTutorial("design");
		s().openTutorial(null);
		expect(s().tutorial).toBeNull();
		const saved = JSON.parse(ls.data.get(STORAGE_KEY) ?? "{}");
		expect(saved.seenTutorials).toEqual(["design"]);
		expect(saved.tutorial).toBeUndefined();
	});

	it("the table settings are remembered and completed with the factory ones", async () => {
		const ls = fakeStorage({ [STORAGE_KEY]: JSON.stringify({ table: { cardSize: 150 } }) });
		const { useUi, DEFAULT_TABLE_PREFS } = await store(ls);
		expect(useUi.getState().table).toEqual({ ...DEFAULT_TABLE_PREFS, cardSize: 150 });
		useUi.getState().setTableSettings({ shadows: false });
		const saved = JSON.parse(ls.data.get(STORAGE_KEY) ?? "{}");
		expect(saved.table.shadows).toBe(false);
		expect(saved.table.cardSize).toBe(150);
	});

	it("with a finger, shadows are off and dice in CSS 3D by default, except what the person chose", async () => {
		const { defaultTablePrefs, DEFAULT_TABLE_PREFS } = await store();
		expect(defaultTablePrefs(false)).toBe(DEFAULT_TABLE_PREFS);
		const touchPrefs = defaultTablePrefs(true);
		expect(touchPrefs.shadows).toBe(false);
		expect(touchPrefs.dice).toBe("css");
		expect(touchPrefs.quality).toBe(244);
		expect({ ...touchPrefs, shadows: true, dice: "auto" }).toEqual(DEFAULT_TABLE_PREFS);
		// On the test machine (no screen) nothing is touched with a finger.
		const { useUi } = await store(fakeStorage());
		expect(useUi.getState().table.shadows).toBe(true);
	});

	it("the card info is remembered", async () => {
		const ls = fakeStorage();
		const { useUi } = await store(ls);
		useUi.getState().setCardInfo(true);
		expect(JSON.parse(ls.data.get(STORAGE_KEY) ?? "{}").cardInfo).toBe(true);
	});

	it("selecting without an anchor keeps the previous one; with null it removes it", async () => {
		const { useUi } = await store();
		const s = useUi.getState;
		s().select(["to"], "to");
		s().select(["to", "b"]);
		expect(s().anchor).toBe("to");
		expect(s().selection).toEqual(["to", "b"]);
		s().select([], null);
		expect(s().anchor).toBeNull();
	});

	it("designing a card switches to the «Design» view; dropping it does not change the view", async () => {
		const { useUi } = await store();
		const s = useUi.getState;
		s().design("c1");
		expect(s().view).toBe("design");
		expect(s().designing).toBe("c1");
		s().setView("library");
		s().design(null);
		expect(s().view).toBe("library");
		expect(s().designing).toBeNull();
	});

	it("opening and announcing store the dialog and the last action", async () => {
		const { useUi } = await store();
		useUi.getState().open({ kind: "edit", id: "x" });
		expect(useUi.getState().dialog).toEqual({ kind: "edit", id: "x" });
		useUi.getState().open(null);
		expect(useUi.getState().dialog).toBeNull();
		useUi.getState().announce("PDF guardado");
		expect(useUi.getState().lastAction).toBe("PDF guardado");
	});
});
