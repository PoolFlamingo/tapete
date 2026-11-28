import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import type { ResolveResult } from "@/bindings/ResolveResult";

/** Los eventos de Rust, de mentira: `on` apunta y `emitir` reparte. */
const bus = vi.hoisted(() => {
	const listeners = new Map<string, Set<(p: unknown) => void>>();
	return {
		oyentes: listeners,
		emitir(ev: string, p: unknown) {
			for (const f of listeners.get(ev) ?? []) f(p);
		},
	};
});

vi.mock("@/lib/ipc", () => ({
	call: vi.fn(),
	on: vi.fn(async (ev: string, f: (p: unknown) => void) => {
		const s = bus.oyentes.get(ev) ?? new Set();
		s.add(f);
		bus.oyentes.set(ev, s);
		return () => s.delete(f);
	}),
}));
vi.mock("@/lib/dialogs", () => ({
	openForImport: vi.fn(),
	remember: vi.fn(),
	saveForExport: vi.fn(),
}));

import { emptySlots } from "@/lib/deck-ops";
import { openForImport, remember } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";
import {
	addCustomImages,
	cancelJob,
	chooseImages,
	genericCardBack,
	loadList,
	reapplyLanguage,
	resolveDecklist,
	uploadCardBack,
	uploadCustomCards,
} from "../actions";

const t = (es: string, p?: Record<string, string | number>) =>
	es.replace(/\{(\w+)\}/g, (_, k) => String(p?.[k]));

const img = (c: string): FaceImage => ({
	blob: c.repeat(64),
	width: 1,
	height: 1,
	origin: "upload",
});

function makeCard(id: string, name = id, extra: Partial<DeckCard> = {}): DeckCard {
	const [b] = emptySlots(1);
	return {
		...b,
		id,
		source: { kind: "scryfall", scryfallId: `s-${id}` },
		front: img("a"),
		meta: { ...b.meta, name: name },
		...extra,
	};
}

function loadCards(cards: DeckCard[]) {
	const deck: Deck = {
		id: "d",
		name: "t",
		decklistText: "",
		cards,
		settings: {} as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
	useDeck.getState().cargar(deck);
	useUi.getState().seleccionar([], null);
	useUi.getState().anunciar(null);
}
const ids = () => useDeck.getState().deck?.cards.map((c) => c.id);
const latest = () => useUi.getState().ultimaAccion;

type Args = Record<string, unknown>;
type JobEnd = { result: ResolveResult | null; error: unknown };
type Responses = { [cmd: string]: ((args: Args) => unknown) | JobEnd | undefined; fin?: JobEnd };

/**
 * Rust de mentira. `resolve_decklist` devuelve el id 7 y, en la siguiente
 * vuelta, manda las fases y el final con `fin`.
 */
function rust(r: Responses) {
	vi.mocked(call).mockImplementation((async (cmd: string, args: Args) => {
		if (cmd === "resolve_decklist" && r.fin) {
			const finished = r.fin;
			setTimeout(() => {
				for (const phase of ["lookup", "images"])
					bus.emitir("resolve://progress", { jobId: 7, progress: { phase, done: 1, total: 2 } });
				bus.emitir("resolve://done", { jobId: 7, ...finished });
			}, 0);
			return 7;
		}
		const f = r[cmd];
		if (typeof f !== "function") throw new Error(`comando inesperado: ${cmd}`);
		return f(args);
	}) as never);
}

const list = (n: number) => ({ lines: [], cardCount: n, invalidCount: 0 });
const result = (cards: DeckCard[], notFound: string[] = []): ResolveResult => ({
	cards,
	unresolved: notFound.map((name, i) => ({ lineNo: i + 1, name, reason: "notFound" })),
});

beforeEach(() => {
	bus.oyentes.clear();
	useJob.getState().terminar();
	useUi.setState({ lang: "en", imagePolicy: "withImage", addTokens: false });
	loadCards([makeCard("x"), makeCard("y")]);
});

describe("resolver", () => {
	it("manda las preferencias del panel y devuelve el resultado", async () => {
		useUi.setState({ lang: "es", imagePolicy: "withImage", addTokens: true });
		const r = result([makeCard("a")]);
		rust({ fin: { result: r, error: null } });
		await expect(resolveDecklist(list(1), t)).resolves.toEqual(r);
		const [cmd, args] = vi.mocked(call).mock.calls[0];
		expect(cmd).toBe("resolve_decklist");
		expect((args as Args).options).toEqual({
			lang: "es",
			imagePolicy: "withImage",
			addTokens: true,
		});
	});

	it("las opciones pueden quitar los tokens aunque el panel los pida", async () => {
		useUi.setState({ addTokens: true });
		rust({ fin: { result: result([]), error: null } });
		await resolveDecklist(list(1), t, { addTokens: false });
		const args = vi.mocked(call).mock.calls[0][1] as { options: { addTokens: boolean } };
		expect(args.options.addTokens).toBe(false);
	});

	it("lleva el trabajo en marcha con sus fases y lo cierra al terminar", async () => {
		const phases: (string | undefined)[] = [];
		const unlisten = useJob.subscribe((s) => phases.push(s.actual?.fase));
		rust({ fin: { result: result([]), error: null } });
		const r = resolveDecklist(list(1), t);
		expect(useJob.getState().actual?.tipo).toBe("resolver");
		await r;
		unlisten();
		expect(phases).toContain("Buscando cartas…");
		expect(phases).toContain("Descargando imágenes…");
		expect(useJob.getState().actual).toBeNull();
	});

	it("con otro trabajo en marcha falla con Busy y no lo pisa", async () => {
		useJob.getState().empezar("exportar", "x");
		await expect(resolveDecklist(list(1), t)).rejects.toEqual({ code: "Busy", params: {} });
		expect(useJob.getState().actual?.tipo).toBe("exportar");
		expect(call).not.toHaveBeenCalled();
	});

	it("cancelado devuelve null", async () => {
		rust({ fin: { result: null, error: { code: "Cancelled", params: {} } } });
		await expect(resolveDecklist(list(1), t)).resolves.toBeNull();
		expect(useJob.getState().actual).toBeNull();
	});

	it("otro error se lanza y el trabajo se cierra igual", async () => {
		rust({ fin: { result: null, error: { code: "Network", params: {} } } });
		await expect(resolveDecklist(list(1), t)).rejects.toEqual({ code: "Network", params: {} });
		expect(useJob.getState().actual).toBeNull();
	});

	it("si Rust no llega a lanzarlo, el trabajo se cierra", async () => {
		rust({});
		await expect(resolveDecklist(list(1), t)).rejects.toThrow();
		expect(useJob.getState().actual).toBeNull();
	});
});

describe("cargarLista", () => {
	it("una lista sin cartas lo dice y no resuelve nada", async () => {
		rust({ parse_decklist: () => list(0) });
		await expect(loadList("// nada", "reemplazar", t)).resolves.toBeNull();
		expect(latest()).toBe("La lista no tiene cartas");
		expect(vi.mocked(call).mock.calls.map((c) => c[0])).toEqual(["parse_decklist"]);
	});

	it("«Cargar lista» reemplaza las cartas y quita la selección", async () => {
		useUi.getState().seleccionar(["x"], "x");
		rust({
			parse_decklist: () => list(2),
			fin: { result: result([makeCard("a"), makeCard("b")]), error: null },
		});
		await expect(loadList("2 Sol Ring", "reemplazar", t)).resolves.toBeNull();
		expect(ids()).toEqual(["a", "b"]);
		expect(useUi.getState().seleccion).toEqual([]);
		expect(latest()).toBe("2 cartas cargadas");
		// Se deshace de una vez.
		useDeck.getState().deshacer();
		expect(ids()).toEqual(["x", "y"]);
	});

	it("«+ Añadir» las pone al final", async () => {
		rust({ parse_decklist: () => list(1), fin: { result: result([makeCard("a")]), error: null } });
		await loadList("Sol Ring", "anadir", t);
		expect(ids()).toEqual(["x", "y", "a"]);
		expect(latest()).toBe("1 cartas añadidas");
	});

	it("avisa de las no encontradas (cinco nombres y el resto contado)", async () => {
		const names = ["A", "B", "C", "D", "E", "F", "G"];
		rust({ parse_decklist: () => list(8), fin: { result: result([], names), error: null } });
		await expect(loadList("…", "anadir", t)).resolves.toBe("Sin encontrar: A, B, C, D, E (+2)");
	});

	it("con cinco no encontradas exactas no pone el «+»", async () => {
		const names = ["A", "B", "C", "D", "E"];
		rust({ parse_decklist: () => list(5), fin: { result: result([], names), error: null } });
		await expect(loadList("…", "anadir", t)).resolves.toBe("Sin encontrar: A, B, C, D, E");
	});

	it("cancelada no cambia nada", async () => {
		rust({
			parse_decklist: () => list(1),
			fin: { result: null, error: { code: "Cancelled", params: {} } },
		});
		await expect(loadList("Sol Ring", "reemplazar", t)).resolves.toBeNull();
		expect(ids()).toEqual(["x", "y"]);
		expect(latest()).toBe("Cancelado: no se ha cambiado nada");
		expect(useDeck.getState().pasado).toHaveLength(0);
	});
});

describe("reaplicarIdioma", () => {
	it("sin cartas de Scryfall sin fijar lo dice y no llama a Rust", async () => {
		loadCards([
			makeCard("a", "A", { locked: true }),
			makeCard("p", "P", { source: { kind: "custom" } }),
		]);
		await expect(reapplyLanguage(t)).resolves.toBeNull();
		expect(latest()).toBe("No hay cartas de Scryfall sin fijar");
		expect(call).not.toHaveBeenCalled();
	});

	it("vuelve a pedir las no fijadas, sin tokens, y conserva id y fijado", async () => {
		loadCards([
			makeCard("a", "Uno"),
			makeCard("b", "Dos", { locked: true }),
			makeCard("c", "Tres"),
		]);
		const only = makeCard("n1", "Uno ES", {
			meta: { ...makeCard("z").meta, name: "Uno ES", lang: "es" },
		});
		const third = makeCard("n3", "Tres ES");
		rust({ fin: { result: result([only, third]), error: null } });
		await reapplyLanguage(t);
		const args = vi.mocked(call).mock.calls[0][1] as {
			list: { cardCount: number };
			options: { addTokens: boolean };
		};
		expect(args.options.addTokens).toBe(false);
		expect(args.list.cardCount).toBe(2);
		const cs = useDeck.getState().deck?.cards ?? [];
		expect(cs.map((c) => [c.id, c.meta.name])).toEqual([
			["a", "Uno ES"],
			["b", "Dos"],
			["c", "Tres ES"],
		]);
		expect(latest()).toBe("Idioma reaplicado a 2 cartas");
	});

	it("cancelado no toca nada", async () => {
		rust({ fin: { result: null, error: { code: "Cancelled", params: {} } } });
		await expect(reapplyLanguage(t)).resolves.toBeNull();
		expect(useDeck.getState().pasado).toHaveLength(0);
	});

	it("sin deck no hace nada", async () => {
		useDeck.setState({ deck: null });
		await expect(reapplyLanguage(t)).resolves.toBeNull();
	});
});

describe("cancelarTrabajo", () => {
	beforeEach(() => vi.mocked(call).mockResolvedValue(true as never));

	it("sin trabajo, o sin id todavía, no hace nada", () => {
		cancelJob();
		useJob.getState().empezar("resolver", "x");
		cancelJob();
		expect(call).not.toHaveBeenCalled();
	});

	it("cancela con el comando de su tipo", () => {
		useJob.getState().empezar("resolver", "x");
		useJob.getState().setId(3);
		cancelJob();
		expect(call).toHaveBeenLastCalledWith("job_cancel", { jobId: 3 });
		useJob.getState().empezar("exportar", "x");
		useJob.getState().setId(4);
		cancelJob();
		expect(call).toHaveBeenLastCalledWith("export_cancel", { jobId: 4 });
	});
});

describe("imágenes propias y reversos", () => {
	it("elegirImagenes: cancelar o no elegir nada da null", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(null);
		await expect(chooseImages(t)).resolves.toBeNull();
		vi.mocked(openForImport).mockResolvedValueOnce([]);
		await expect(chooseImages(t)).resolves.toBeNull();
		expect(call).not.toHaveBeenCalled();
	});

	it("elegirImagenes: pide imágenes (una o varias) y las mete en el almacén", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/b.png"]);
		rust({ blob_import_files: () => [img("b")] });
		const r = await chooseImages(t, false);
		expect(r).toEqual({ rutas: ["/a/b.png"], imagenes: [img("b")] });
		const options = vi.mocked(openForImport).mock.calls[0][0];
		expect(options.multiple).toBe(false);
		expect(options.filters?.[0].extensions).toEqual(["png", "jpg", "jpeg", "webp"]);
	});

	it("anadirPropias: recuerda la carpeta, nombra por el fichero e inserta donde se diga", async () => {
		rust({ blob_import_files: (a) => (a.paths as string[]).map((_, i) => img(String(i))) });
		await addCustomImages(["/fotos/Mi Carta.final.png", "C:\\x\\otra.jpg"], t, 1);
		expect(remember).toHaveBeenCalledWith("importar", "/fotos/Mi Carta.final.png");
		const cs = useDeck.getState().deck?.cards ?? [];
		expect(cs.map((c) => c.meta.name)).toEqual(["x", "Mi Carta.final", "otra", "y"]);
		expect(cs[1].source).toEqual({ kind: "custom" });
		expect(cs[1].front).toEqual(img("0"));
		expect(latest()).toBe("2 imágenes propias añadidas");
	});

	it("anadirPropias sin rutas no recuerda nada", async () => {
		rust({ blob_import_files: () => [] });
		await addCustomImages([], t);
		expect(remember).not.toHaveBeenCalled();
		expect(ids()).toEqual(["x", "y"]);
	});

	it("subirCartasPropias las pone al final; cancelar no cambia nada", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(null);
		await uploadCustomCards(t);
		expect(useDeck.getState().pasado).toHaveLength(0);
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/uno.webp"]);
		rust({ blob_import_files: () => [img("c")] });
		await uploadCustomCards(t);
		expect(useDeck.getState().deck?.cards.at(-1)?.meta.name).toBe("uno");
		expect(latest()).toBe("1 imágenes propias añadidas");
	});

	it("subirReverso: la primera imagen pasa a ser el reverso del deck", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/dorso.png"]);
		rust({ blob_import_files: () => [img("d")] });
		await uploadCardBack(t);
		expect(useDeck.getState().deck?.defaultBack).toEqual(img("d"));
		expect(latest()).toBe("Reverso del deck cambiado");
	});

	it("subirReverso: si el almacén no devuelve imagen, no cambia nada", async () => {
		vi.mocked(openForImport).mockResolvedValueOnce(["/a/roto.png"]);
		rust({ blob_import_files: () => [] });
		await uploadCardBack(t);
		expect(useDeck.getState().deck?.defaultBack).toBeNull();
		expect(useDeck.getState().pasado).toHaveLength(0);
	});

	it("reversoGenerico: pone el de la app y se puede deshacer", async () => {
		rust({ blob_generic_back: () => img("g") });
		await genericCardBack(t);
		expect(useDeck.getState().deck?.defaultBack).toEqual(img("g"));
		expect(latest()).toBe("Reverso genérico restablecido");
		useDeck.getState().deshacer();
		expect(useDeck.getState().deck?.defaultBack).toBeNull();
	});
});
