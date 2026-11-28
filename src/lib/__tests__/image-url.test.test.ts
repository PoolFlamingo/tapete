import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PrintSettings } from "@/bindings/PrintSettings";

const convertFileSrc = vi.fn((_path: string, scheme: string) => `${scheme}://localhost`);
vi.mock("@tauri-apps/api/core", () => ({
	convertFileSrc: (path: string, scheme: string) => convertFileSrc(path, scheme),
}));

async function loadModule() {
	vi.resetModules();
	return await import("@/lib/image-url");
}

const settings = {
	edgeDarkening: 3,
	bleedMode: "mirror",
	fillCorners: false,
	cardSize: { widthMm: 63, heightMm: 88 },
} as unknown as PrintSettings;

/** Deshace el base64url sin relleno de la URL. */
function decode(b64: string): unknown {
	const normal = b64.replace(/-/g, "+").replace(/_/g, "/");
	const padding = normal + "=".repeat((4 - (normal.length % 4)) % 4);
	return JSON.parse(
		new TextDecoder().decode(Uint8Array.from(atob(padding), (c) => c.charCodeAt(0))),
	);
}

describe("URLs del protocolo de imágenes", () => {
	beforeEach(() => {
		convertFileSrc.mockReset();
		convertFileSrc.mockImplementation((_r, e) => `${e}://localhost`);
	});

	it("añade la barra final a la base y la calcula una sola vez", async () => {
		const m = await loadModule();
		expect(m.searchUrl("abc")).toBe("pbimg://localhost/t/abc");
		expect(m.designUrl("h1", 488)).toBe("pbimg://localhost/d/h1/488");
		expect(m.layerUrl("h1", 745)).toBe("pbimg://localhost/c/h1/745");
		expect(m.artUrl("b1", 2000)).toBe("pbimg://localhost/b/b1/2000");
		expect(convertFileSrc).toHaveBeenCalledTimes(1);
		expect(convertFileSrc).toHaveBeenCalledWith("", "pbimg");
	});

	it("respeta la base de Windows tal cual si ya acaba en barra", async () => {
		convertFileSrc.mockImplementation(() => "http://pbimg.localhost/");
		const m = await loadModule();
		expect(m.searchUrl("x")).toBe("http://pbimg.localhost/t/x");
	});

	it("sin Tauri (convertFileSrc falla) usa pbimg://localhost/", async () => {
		convertFileSrc.mockImplementation(() => {
			throw new Error("sin ventana");
		});
		const m = await loadModule();
		expect(m.designUrl("h", 146)).toBe("pbimg://localhost/d/h/146");
	});

	it("la miniatura lleva los parámetros en base64url sin relleno y se pueden leer", async () => {
		const m = await loadModule();
		const p = m.encodeParams(settings, null, true, 3);
		const url = m.thumbnailUrl("blob123", p, 745);
		const parts = url.replace("pbimg://localhost/", "").split("/");
		expect(parts[0]).toBe("r");
		expect(parts[1]).toBe("blob123");
		expect(parts[3]).toBe("745");
		expect(parts[2]).not.toMatch(/[+/=]/);
		expect(decode(parts[2])).toEqual(p);
	});

	it("los mismos parámetros dan la misma URL (la caché depende de ello)", async () => {
		const m = await loadModule();
		const a = m.thumbnailUrl("b", m.encodeParams(settings, null, false, 0), 488);
		const b = m.thumbnailUrl("b", m.encodeParams(settings, null, false, 0), 488);
		expect(a).toBe(b);
		const c = m.thumbnailUrl("b", m.encodeParams(settings, null, true, 0), 488);
		expect(c).not.toBe(a);
	});

	it("parametros: sin edición usa la neutra y copia los ajustes del deck", async () => {
		const m = await loadModule();
		const p = m.encodeParams(settings, null, false, 1.5);
		expect(p).toEqual({
			edits: m.NEUTRAL_EDITS,
			edge: 3,
			back: false,
			bleedMm: 1.5,
			bleedMode: "mirror",
			fillCorners: false,
			card: { widthMm: 63, heightMm: 88 },
		});
		const edits = { ...m.NEUTRAL_EDITS, rotation: "r90" } as typeof m.NEUTRAL_EDITS;
		expect(m.encodeParams(settings, edits, false, 0).edits).toBe(edits);
	});

	it("la edición neutra no cambia nada y los anchos van de menor a mayor", async () => {
		const m = await loadModule();
		expect(m.NEUTRAL_EDITS.rotation).toBe("r0");
		expect(m.NEUTRAL_EDITS.crop).toEqual({ zoom: 1, offsetX: 0, offsetY: 0 });
		expect(Object.values(m.NEUTRAL_EDITS.adjust).every((v) => v === 0)).toBe(true);
		expect([...m.WIDTHS]).toEqual([...m.WIDTHS].sort((a, b) => a - b));
	});
});
