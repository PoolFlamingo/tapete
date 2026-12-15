import { afterEach, describe, expect, it, vi } from "vitest";
import { upgradeLibraryPrefs, upgradePanelLayouts, upgradeScreenPrefs } from "../stored-prefs";

afterEach(() => {
	vi.unstubAllGlobals();
});

describe("preferences saved by 4.1", () => {
	it("are rewritten with the new names, once", () => {
		const old = { actualizarSola: false, mesa: { fantasma: false, contadoresPropios: ["mesa"] } };
		const upgraded = upgradeScreenPrefs(old);
		expect(upgraded).toEqual({
			autoUpdate: false,
			table: { ghost: false, customCounters: ["mesa"] },
		});
		expect(upgradeScreenPrefs(upgraded)).toEqual(upgraded);
	});

	it("a new name already there wins over the old one", () => {
		expect(upgradeLibraryPrefs({ vista: "lista", view: "grid" })).toEqual({ view: "grid" });
	});

	it("panel sizes follow the new panel ids", () => {
		const data = new Map([
			["react-resizable-panels:tapete.paneles", '{"izquierda":30,"centro":70}'],
		]);
		vi.stubGlobal("localStorage", {
			getItem: (k: string) => data.get(k) ?? null,
			setItem: (k: string, v: string) => void data.set(k, v),
		});
		upgradePanelLayouts(["tapete.paneles", "tapete.panel-lista"]);
		expect([...data.entries()]).toEqual([
			["react-resizable-panels:tapete.paneles", '{"left":30,"center":70}'],
		]);
	});
});
