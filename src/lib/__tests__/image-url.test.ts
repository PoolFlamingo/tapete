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

/** Decodes the URL's unpadded base64url. */
function decode(b64: string): unknown {
	const normal = b64.replace(/-/g, "+").replace(/_/g, "/");
	const padding = normal + "=".repeat((4 - (normal.length % 4)) % 4);
	return JSON.parse(
		new TextDecoder().decode(Uint8Array.from(atob(padding), (c) => c.charCodeAt(0))),
	);
}

describe("image protocol URLs", () => {
	beforeEach(() => {
		convertFileSrc.mockReset();
		convertFileSrc.mockImplementation((_r, e) => `${e}://localhost`);
	});

	it("appends the trailing slash to the base and computes it only once", async () => {
		const m = await loadModule();
		expect(m.searchUrl("abc")).toBe("tapimg://localhost/t/abc");
		expect(m.designUrl("h1", 488)).toBe("tapimg://localhost/d/h1/488");
		expect(m.layerUrl("h1", 745)).toBe("tapimg://localhost/c/h1/745");
		expect(m.artUrl("b1", 2000)).toBe("tapimg://localhost/b/b1/2000");
		expect(convertFileSrc).toHaveBeenCalledTimes(1);
		expect(convertFileSrc).toHaveBeenCalledWith("", "tapimg");
	});

	it("keeps the Windows base as is if it already ends in a slash", async () => {
		convertFileSrc.mockImplementation(() => "http://tapimg.localhost/");
		const m = await loadModule();
		expect(m.searchUrl("x")).toBe("http://tapimg.localhost/t/x");
	});

	it("without Tauri (convertFileSrc fails) it uses tapimg://localhost/", async () => {
		convertFileSrc.mockImplementation(() => {
			throw new Error("sin ventana");
		});
		const m = await loadModule();
		expect(m.designUrl("h", 146)).toBe("tapimg://localhost/d/h/146");
	});

	it("the thumbnail carries the parameters in unpadded base64url and they can be read", async () => {
		const m = await loadModule();
		const p = m.encodeParams(settings, null, true, 3);
		const url = m.thumbnailUrl("blob123", p, 745);
		const parts = url.replace("tapimg://localhost/", "").split("/");
		expect(parts[0]).toBe("r");
		expect(parts[1]).toBe("blob123");
		expect(parts[3]).toBe("745");
		expect(parts[2]).not.toMatch(/[+/=]/);
		expect(decode(parts[2])).toEqual(p);
	});

	it("the same parameters give the same URL (the cache depends on it)", async () => {
		const m = await loadModule();
		const a = m.thumbnailUrl("b", m.encodeParams(settings, null, false, 0), 488);
		const b = m.thumbnailUrl("b", m.encodeParams(settings, null, false, 0), 488);
		expect(a).toBe(b);
		const c = m.thumbnailUrl("b", m.encodeParams(settings, null, true, 0), 488);
		expect(c).not.toBe(a);
	});

	it("parameters: without edits it uses the neutral one and copies the deck's settings", async () => {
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

	it("the neutral edit changes nothing and the widths go from smallest to largest", async () => {
		const m = await loadModule();
		expect(m.NEUTRAL_EDITS.rotation).toBe("r0");
		expect(m.NEUTRAL_EDITS.crop).toEqual({ zoom: 1, offsetX: 0, offsetY: 0 });
		expect(Object.values(m.NEUTRAL_EDITS.adjust).every((v) => v === 0)).toBe(true);
		expect([...m.WIDTHS]).toEqual([...m.WIDTHS].sort((a, b) => a - b));
	});
});
