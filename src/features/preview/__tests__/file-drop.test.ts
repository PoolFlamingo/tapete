import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** Fake Tauri webview: it stores the drag handler. */
const tauri = vi.hoisted(() => ({
	manejador: null as ((ev: unknown) => void) | null,
	dejar: vi.fn(),
	/** What `onDragDropEvent` takes to resolve (resolved by hand). */
	soltarPromesa: null as (() => void) | null,
	fallar: false,
	esperar: false,
}));

vi.mock("@tauri-apps/api/webview", () => ({
	getCurrentWebview: () => ({
		onDragDropEvent: (f: (ev: unknown) => void) => {
			if (tauri.fallar) return Promise.reject(new Error("outside Tauri"));
			tauri.manejador = f;
			if (!tauri.esperar) return Promise.resolve(tauri.dejar);
			return new Promise((r) => {
				tauri.soltarPromesa = () => r(tauri.dejar);
			});
		},
	}),
}));

/** Fake platform: desktop unless the test says otherwise. */
const platform = vi.hoisted(() => ({ movil: false }));
vi.mock("@/lib/platform", () => ({ isMobile: async () => platform.movil }));

/** Fake `useEffect`: runs it right away and keeps its cleanup. */
const effect = vi.hoisted(() => ({ limpiar: null as (() => void) | null }));
vi.mock("react", async (original) => ({
	...(await original<typeof import("react")>()),
	useEffect: (f: () => (() => void) | undefined) => {
		effect.limpiar = f() ?? null;
	},
}));

vi.mock("@/components/language-provider", () => ({
	markForTranslation: (s: string) => s,
	useLang: () => ({
		t: (s: string) => s,
		mensaje: (e: unknown) => `error: ${(e as { code: string }).code}`,
	}),
}));
vi.mock("sonner", () => ({ toast: { error: vi.fn() } }));
vi.mock("../card-actions", () => ({ replaceWithFile: vi.fn(async () => {}) }));
vi.mock("@/features/decklist/actions", async (original) => ({
	...(await original<typeof import("@/features/decklist/actions")>()),
	addCustomImages: vi.fn(async () => {}),
}));

import { toast } from "sonner";
import { addCustomImages } from "@/features/decklist/actions";
import { useRecognize } from "@/stores/recognize-store";
import { replaceWithFile } from "../card-actions";
import { dropFiles, imagesOnly, useFileDrop } from "../file-drop";

const t = (s: string) => s;
const nothing = () => undefined;
const nextTick = () => new Promise((r) => setTimeout(r, 0));

describe("imagesOnly", () => {
	it("keeps png, jpg, jpeg and webp, ignoring case", () => {
		expect(
			imagesOnly([
				"/a/uno.png",
				"/a/dos.JPG",
				"/a/tres.Jpeg",
				"/a/cuatro.webp",
				"/a/lista.txt",
				"/a/deck.pbdeck",
				"/a/anim.gif",
			]),
		).toEqual(["/a/uno.png", "/a/dos.JPG", "/a/tres.Jpeg", "/a/cuatro.webp"]);
	});

	it("looks only at the last extension", () => {
		expect(imagesOnly(["/a/carta.png.txt", "/a/carta.txt.png"])).toEqual(["/a/carta.txt.png"]);
	});

	it("a file without an extension does not count, even if its folder has a dot", () => {
		expect(imagesOnly(["/a/fotos.png/carta", "/a/png", "C:\\x.jpg\\carta"])).toEqual([]);
	});

	it("Windows paths", () => {
		expect(imagesOnly(["C:\\Users\\yo\\Carta.PNG"])).toEqual(["C:\\Users\\yo\\Carta.PNG"]);
	});
});

describe("dropFiles", () => {
	it("without images it does nothing (it does not even look where they were dropped)", () => {
		const cardAt = vi.fn(nothing);
		expect(dropFiles(["/a/x.txt"], { x: 1, y: 1 }, 1, cardAt, t)).toBeNull();
		expect(dropFiles([], { x: 1, y: 1 }, 1, cardAt, t)).toBeNull();
		expect(cardAt).not.toHaveBeenCalled();
		expect(addCustomImages).not.toHaveBeenCalled();
	});

	it("on a card it replaces it with the first image", async () => {
		await dropFiles(["/a/l.txt", "/a/1.png", "/a/2.png"], { x: 1, y: 1 }, 1, () => "c7", t);
		expect(replaceWithFile).toHaveBeenCalledWith("c7", "/a/1.png");
		expect(addCustomImages).not.toHaveBeenCalled();
	});

	it("outside the cards it adds all the images as custom cards", async () => {
		await dropFiles(["/a/1.png", "/a/l.txt", "/a/2.webp"], { x: 1, y: 1 }, 1, nothing, t);
		expect(addCustomImages).toHaveBeenCalledWith(["/a/1.png", "/a/2.webp"], t);
		expect(replaceWithFile).not.toHaveBeenCalled();
	});

	it("converts Tauri's physical pixels to CSS pixels", () => {
		const cardAt = vi.fn(nothing);
		dropFiles(["/a/1.png"], { x: 300, y: 150 }, 1.5, cardAt, t);
		expect(cardAt).toHaveBeenCalledWith(200, 100);
	});

	it("returns the promise so that the error can be reported", async () => {
		vi.mocked(addCustomImages).mockRejectedValueOnce({ code: "Io" });
		await expect(dropFiles(["/a/1.png"], { x: 0, y: 0 }, 1, nothing, t)).rejects.toEqual({
			code: "Io",
		});
	});
});

describe("useFileDrop", () => {
	beforeEach(() => {
		tauri.manejador = null;
		tauri.soltarPromesa = null;
		tauri.fallar = false;
		tauri.esperar = false;
		platform.movil = false;
		effect.limpiar = null;
		useRecognize.setState({ abierto: false });
		vi.stubGlobal("window", { devicePixelRatio: 2 });
		vi.stubGlobal("document", {
			elementFromPoint: (x: number, y: number) =>
				x === 50 && y === 25
					? { closest: () => ({ dataset: { carta: "c1" } }) }
					: { closest: () => null },
		});
	});
	afterEach(() => {
		vi.unstubAllGlobals();
	});

	const drop = (paths: string[], x: number, y: number, type = "drop") =>
		tauri.manejador?.({ payload: { type, paths, position: { x, y } } });

	it("dropping on a card (with the screen scale) replaces it", async () => {
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 100, 50);
		expect(replaceWithFile).toHaveBeenCalledWith("c1", "/a/1.png");
	});

	it("dropping outside the cards adds them", async () => {
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10);
		expect(addCustomImages).toHaveBeenCalledWith(["/a/1.png"], expect.any(Function));
	});

	it("with “Identify by photo” open it adds nothing: the photos are for it", async () => {
		useRecognize.setState({ abierto: true });
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10);
		drop(["/a/1.png"], 50, 25);
		expect(addCustomImages).not.toHaveBeenCalled();
		expect(replaceWithFile).not.toHaveBeenCalled();
	});

	it("with the scale undefined it uses 1", async () => {
		vi.stubGlobal("window", { devicePixelRatio: 0 });
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 50, 25);
		expect(replaceWithFile).toHaveBeenCalledWith("c1", "/a/1.png");
	});

	it("only acts on drop (not on hover)", async () => {
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10, "over");
		drop(["/a/1.png"], 10, 10, "enter");
		expect(addCustomImages).not.toHaveBeenCalled();
	});

	it("an import failure shows in a notice", async () => {
		vi.mocked(addCustomImages).mockRejectedValueOnce({ code: "Io" });
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10);
		await nextTick();
		expect(toast.error).toHaveBeenCalledWith("error: Io");
	});

	it("on unmount it stops listening", async () => {
		useFileDrop();
		await nextTick();
		effect.limpiar?.();
		expect(tauri.dejar).toHaveBeenCalledTimes(1);
	});

	it("on mobile it listens to nothing: files are not dropped onto the app", async () => {
		platform.movil = true;
		useFileDrop();
		await nextTick();
		expect(tauri.manejador).toBeNull();
	});

	it("if unmounted before knowing the platform, it never starts listening", async () => {
		useFileDrop();
		effect.limpiar?.();
		await nextTick();
		expect(tauri.manejador).toBeNull();
	});

	it("if unmounted before Tauri answers, it stops listening when it does", async () => {
		tauri.esperar = true;
		useFileDrop();
		await nextTick();
		effect.limpiar?.();
		expect(tauri.dejar).not.toHaveBeenCalled();
		tauri.soltarPromesa?.();
		await nextTick();
		expect(tauri.dejar).toHaveBeenCalledTimes(1);
	});

	it("outside Tauri it does not crash", async () => {
		tauri.fallar = true;
		useFileDrop();
		await nextTick();
		expect(() => effect.limpiar?.()).not.toThrow();
	});
});
