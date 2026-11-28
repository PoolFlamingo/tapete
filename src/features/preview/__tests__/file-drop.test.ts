import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** El webview de Tauri, de mentira: guarda el manejador del arrastre. */
const tauri = vi.hoisted(() => ({
	manejador: null as ((ev: unknown) => void) | null,
	dejar: vi.fn(),
	/** Lo que tarda en cumplirse `onDragDropEvent` (se resuelve a mano). */
	soltarPromesa: null as (() => void) | null,
	fallar: false,
	esperar: false,
}));

vi.mock("@tauri-apps/api/webview", () => ({
	getCurrentWebview: () => ({
		onDragDropEvent: (f: (ev: unknown) => void) => {
			if (tauri.fallar) return Promise.reject(new Error("fuera de Tauri"));
			tauri.manejador = f;
			if (!tauri.esperar) return Promise.resolve(tauri.dejar);
			return new Promise((r) => {
				tauri.soltarPromesa = () => r(tauri.dejar);
			});
		},
	}),
}));

/** La plataforma, de mentira: escritorio salvo que el test diga lo contrario. */
const platform = vi.hoisted(() => ({ movil: false }));
vi.mock("@/lib/platform", () => ({ isMobile: async () => platform.movil }));

/** `useEffect` de mentira: lo ejecuta ya y guarda su limpieza. */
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

describe("soloImagenes", () => {
	it("se queda con png, jpg, jpeg y webp, sin mirar mayúsculas", () => {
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

	it("mira solo la última extensión", () => {
		expect(imagesOnly(["/a/carta.png.txt", "/a/carta.txt.png"])).toEqual(["/a/carta.txt.png"]);
	});

	it("un fichero sin extensión no cuenta, aunque su carpeta lleve punto", () => {
		expect(imagesOnly(["/a/fotos.png/carta", "/a/png", "C:\\x.jpg\\carta"])).toEqual([]);
	});

	it("rutas de Windows", () => {
		expect(imagesOnly(["C:\\Users\\yo\\Carta.PNG"])).toEqual(["C:\\Users\\yo\\Carta.PNG"]);
	});
});

describe("soltarFicheros", () => {
	it("sin imágenes no hace nada (ni mira dónde se soltó)", () => {
		const cardAt = vi.fn(nothing);
		expect(dropFiles(["/a/x.txt"], { x: 1, y: 1 }, 1, cardAt, t)).toBeNull();
		expect(dropFiles([], { x: 1, y: 1 }, 1, cardAt, t)).toBeNull();
		expect(cardAt).not.toHaveBeenCalled();
		expect(addCustomImages).not.toHaveBeenCalled();
	});

	it("sobre una carta la reemplaza con la primera imagen", async () => {
		await dropFiles(["/a/l.txt", "/a/1.png", "/a/2.png"], { x: 1, y: 1 }, 1, () => "c7", t);
		expect(replaceWithFile).toHaveBeenCalledWith("c7", "/a/1.png");
		expect(addCustomImages).not.toHaveBeenCalled();
	});

	it("fuera de las cartas añade todas las imágenes como propias", async () => {
		await dropFiles(["/a/1.png", "/a/l.txt", "/a/2.webp"], { x: 1, y: 1 }, 1, nothing, t);
		expect(addCustomImages).toHaveBeenCalledWith(["/a/1.png", "/a/2.webp"], t);
		expect(replaceWithFile).not.toHaveBeenCalled();
	});

	it("pasa los píxeles físicos de Tauri a píxeles CSS", () => {
		const cardAt = vi.fn(nothing);
		dropFiles(["/a/1.png"], { x: 300, y: 150 }, 1.5, cardAt, t);
		expect(cardAt).toHaveBeenCalledWith(200, 100);
	});

	it("devuelve la promesa para poder avisar del error", async () => {
		vi.mocked(addCustomImages).mockRejectedValueOnce({ code: "Io" });
		await expect(dropFiles(["/a/1.png"], { x: 0, y: 0 }, 1, nothing, t)).rejects.toEqual({
			code: "Io",
		});
	});
});

describe("useArrastrarFicheros", () => {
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

	it("soltar sobre una carta (con la escala de la pantalla) la reemplaza", async () => {
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 100, 50);
		expect(replaceWithFile).toHaveBeenCalledWith("c1", "/a/1.png");
	});

	it("soltar fuera de las cartas las añade", async () => {
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10);
		expect(addCustomImages).toHaveBeenCalledWith(["/a/1.png"], expect.any(Function));
	});

	it("con «Identificar por foto» abierto no añade nada: las fotos son para él", async () => {
		useRecognize.setState({ abierto: true });
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10);
		drop(["/a/1.png"], 50, 25);
		expect(addCustomImages).not.toHaveBeenCalled();
		expect(replaceWithFile).not.toHaveBeenCalled();
	});

	it("con la escala sin definir usa 1", async () => {
		vi.stubGlobal("window", { devicePixelRatio: 0 });
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 50, 25);
		expect(replaceWithFile).toHaveBeenCalledWith("c1", "/a/1.png");
	});

	it("solo actúa al soltar (no al pasar por encima)", async () => {
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10, "over");
		drop(["/a/1.png"], 10, 10, "enter");
		expect(addCustomImages).not.toHaveBeenCalled();
	});

	it("un fallo al importar sale en un aviso", async () => {
		vi.mocked(addCustomImages).mockRejectedValueOnce({ code: "Io" });
		useFileDrop();
		await nextTick();
		drop(["/a/1.png"], 10, 10);
		await nextTick();
		expect(toast.error).toHaveBeenCalledWith("error: Io");
	});

	it("al desmontar deja de escuchar", async () => {
		useFileDrop();
		await nextTick();
		effect.limpiar?.();
		expect(tauri.dejar).toHaveBeenCalledTimes(1);
	});

	it("en móvil no escucha nada: no se sueltan ficheros sobre la app", async () => {
		platform.movil = true;
		useFileDrop();
		await nextTick();
		expect(tauri.manejador).toBeNull();
	});

	it("si se desmonta antes de saber la plataforma, no llega a escuchar", async () => {
		useFileDrop();
		effect.limpiar?.();
		await nextTick();
		expect(tauri.manejador).toBeNull();
	});

	it("si se desmonta antes de que Tauri conteste, deja de escuchar al contestar", async () => {
		tauri.esperar = true;
		useFileDrop();
		await nextTick();
		effect.limpiar?.();
		expect(tauri.dejar).not.toHaveBeenCalled();
		tauri.soltarPromesa?.();
		await nextTick();
		expect(tauri.dejar).toHaveBeenCalledTimes(1);
	});

	it("fuera de Tauri no revienta", async () => {
		tauri.fallar = true;
		useFileDrop();
		await nextTick();
		expect(() => effect.limpiar?.()).not.toThrow();
	});
});
