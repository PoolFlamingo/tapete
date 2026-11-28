import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Deck } from "@/bindings/Deck";
import type { ExportResult } from "@/bindings/ExportResult";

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
vi.mock("@/lib/dialogs", () => ({ saveForExport: vi.fn() }));
const mobilePlatform = vi.hoisted(() => ({ movil: false }));
vi.mock("@/lib/platform", () => ({ isMobile: async () => mobilePlatform.movil }));
vi.mock("sonner", () => ({ toast: { error: vi.fn(), success: vi.fn() } }));

import { toast } from "sonner";
import { emptySlots } from "@/lib/deck-ops";
import { saveForExport } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";
import {
	askDestination,
	exportCalibration,
	exportTo,
	megabytes,
	needsWarning,
	safeName,
	shareList,
	sharePackage,
	sharePdf,
	WARNING_BYTES,
} from "../actions";

const t = (es: string, p?: Record<string, string | number>) =>
	es.replace(/\{(\w+)\}/g, (_, k) => String(p?.[k]));

function load(name = "Mi deck") {
	const deck: Deck = {
		id: "d",
		name: name,
		decklistText: "",
		cards: emptySlots(3),
		settings: { designLang: "es" } as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
	useDeck.getState().cargar(deck);
	useUi.getState().anunciar(null);
}

type Args = Record<string, unknown>;

/** Rust de mentira: `export_pdf` devuelve el id 9 y luego manda fases y final. */
function rust(end: { result: ExportResult | null; error: unknown } | null, others: Args = {}) {
	vi.mocked(call).mockImplementation((async (cmd: string) => {
		if (cmd === "export_pdf") {
			if (!end) throw { code: "Io", params: {} };
			setTimeout(() => {
				for (const phase of ["prepare", "compose", "write"])
					bus.emitir("export://progress", { jobId: 9, phase, done: 1, total: 3 });
				bus.emitir("export://done", { jobId: 9, ...end });
			}, 0);
			return 9;
		}
		return others[cmd] ?? null;
	}) as never);
}

const outcome = (paths: string[], pages = 6): ExportResult => ({
	paths,
	pages,
	sheets: 3,
	bytes: 12 * 1024 * 1024,
});

/** Las opciones del último `toast.success`. */
function lastToast() {
	const c = vi.mocked(toast.success).mock.calls.at(-1);
	return { texto: c?.[0], opciones: c?.[1] as Record<string, unknown> | undefined };
}

beforeEach(() => {
	mobilePlatform.movil = false;
	bus.oyentes.clear();
	useJob.getState().terminar();
	load();
});

describe("megas y nombreSeguro", () => {
	it("megas redondea a MB enteros", () => {
		expect(megabytes(0)).toBe("0 MB");
		expect(megabytes(1.4 * 1024 * 1024)).toBe("1 MB");
		expect(megabytes(1.5 * 1024 * 1024)).toBe("2 MB");
		expect(megabytes(WARNING_BYTES)).toBe("500 MB");
	});

	it("nombreSeguro quita lo que los sistemas no admiten", () => {
		expect(safeName("Mi deck", "pdf")).toBe("Mi deck.pdf");
		expect(safeName('a/b\\c:d*e?f"g<h>i|j', "pdf")).toBe("a b c d e f g h i j.pdf");
		expect(safeName("a//b", "pdf")).toBe("a b.pdf");
		expect(safeName("  Atraxa  ", "png")).toBe("Atraxa.png");
	});

	it("nombreSeguro con un nombre vacío o solo de símbolos usa «deck»", () => {
		expect(safeName("", "pdf")).toBe("deck.pdf");
		expect(safeName("   ", "pdf")).toBe("deck.pdf");
		expect(safeName("///", "pdf")).toBe("deck.pdf");
	});

	it("nombreSeguro respeta los acentos y la ñ", () => {
		expect(safeName("Niño Ñandú", "pdf")).toBe("Niño Ñandú.pdf");
	});
});

describe("pedirDestino", () => {
	it("propone el nombre del deck limpio y devuelve la ruta elegida", async () => {
		load("Elfos: v2");
		vi.mocked(saveForExport).mockResolvedValueOnce("/tmp/x.pdf");
		await expect(askDestination(t)).resolves.toBe("/tmp/x.pdf");
		const [options, name] = vi.mocked(saveForExport).mock.calls[0];
		expect(name).toBe("Elfos  v2.pdf");
		expect(options.filters).toEqual([{ name: "PDF", extensions: ["pdf"] }]);
	});

	it("sin deck no abre el diálogo", async () => {
		useDeck.setState({ deck: null });
		await expect(askDestination(t)).resolves.toBeNull();
		expect(saveForExport).not.toHaveBeenCalled();
	});
});

describe("exportarA", () => {
	it("manda la instantánea del store, no lo guardado", async () => {
		rust({ result: outcome(["/tmp/a.pdf"]), error: null });
		const deck = useDeck.getState().deck;
		await exportTo("/tmp/a.pdf", t);
		expect(call).toHaveBeenCalledWith("export_pdf", { deck, path: "/tmp/a.pdf", lang: "en" });
	});

	it("al terminar lo anuncia y ofrece abrirlo o verlo en la carpeta", async () => {
		rust({ result: outcome(["/tmp/a.pdf"]), error: null });
		const r = await exportTo("/tmp/a.pdf", t);
		expect(r?.pages).toBe(6);
		expect(useUi.getState().ultimaAccion).toBe("PDF guardado (6 páginas)");
		const { texto: text, opciones: options } = lastToast();
		expect(text).toBe("PDF guardado (6 páginas)");
		expect(options?.description).toBe("12 MB · /tmp/a.pdf");
		(options?.action as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("export_open", { path: "/tmp/a.pdf" });
		(options?.cancel as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("export_reveal", { path: "/tmp/a.pdf" });
		expect(useJob.getState().actual).toBeNull();
	});

	it("partido en varios ficheros lo dice y abre el primero", async () => {
		rust({ result: outcome(["/tmp/a-1.pdf", "/tmp/a-2.pdf"], 40), error: null });
		await exportTo("/tmp/a.pdf", t);
		expect(useUi.getState().ultimaAccion).toBe("PDF guardado en 2 ficheros (40 páginas)");
		expect(lastToast().opciones?.description).toBe("12 MB · /tmp/a-1.pdf");
	});

	it("pasa por las tres fases", async () => {
		const phases: (string | undefined)[] = [];
		const unlisten = useJob.subscribe((s) => phases.push(s.actual?.fase));
		rust({ result: outcome(["/tmp/a.pdf"]), error: null });
		await exportTo("/tmp/a.pdf", t);
		unlisten();
		expect(phases).toEqual(
			expect.arrayContaining([
				"Preparando imágenes…",
				"Componiendo páginas…",
				"Escribiendo el PDF…",
			]),
		);
	});

	it("cancelada: lo anuncia, devuelve null y no saca el aviso de hecho", async () => {
		rust({ result: null, error: { code: "Cancelled", params: {} } });
		await expect(exportTo("/tmp/a.pdf", t)).resolves.toBeNull();
		expect(useUi.getState().ultimaAccion).toBe("Exportación cancelada");
		expect(toast.success).not.toHaveBeenCalled();
		expect(useJob.getState().actual).toBeNull();
	});

	it("un error de Rust se lanza y el trabajo se cierra", async () => {
		rust({ result: null, error: { code: "Io", params: { ruta: "/x" } } });
		await expect(exportTo("/tmp/a.pdf", t)).rejects.toEqual({
			code: "Io",
			params: { ruta: "/x" },
		});
		expect(useJob.getState().actual).toBeNull();
	});

	it("si no llega a lanzarse, también se cierra", async () => {
		rust(null);
		await expect(exportTo("/tmp/a.pdf", t)).rejects.toEqual({ code: "Io", params: {} });
		expect(useJob.getState().actual).toBeNull();
	});

	it("con otro trabajo en marcha falla con Busy", async () => {
		useJob.getState().empezar("resolver", "x");
		await expect(exportTo("/tmp/a.pdf", t)).rejects.toEqual({ code: "Busy", params: {} });
		expect(useJob.getState().actual?.tipo).toBe("resolver");
		expect(call).not.toHaveBeenCalled();
	});

	it("sin deck devuelve null sin empezar nada", async () => {
		useDeck.setState({ deck: null });
		await expect(exportTo("/tmp/a.pdf", t)).resolves.toBeNull();
		expect(useJob.getState().actual).toBeNull();
	});

	it("sin resultado ni error (no debería pasar) devuelve null sin avisar", async () => {
		rust({ result: null, error: null });
		await expect(exportTo("/tmp/a.pdf", t)).resolves.toBeNull();
		expect(toast.success).not.toHaveBeenCalled();
	});
});

describe("exportarCalibracion", () => {
	it("si se cancela el diálogo no llama a Rust", async () => {
		vi.mocked(saveForExport).mockResolvedValueOnce(null);
		await exportCalibration(t);
		expect(call).not.toHaveBeenCalled();
	});

	it("manda los ajustes del deck y los textos ya traducidos", async () => {
		vi.mocked(saveForExport).mockResolvedValueOnce("/tmp/cal.pdf");
		rust(null, { export_calibration: "/tmp/cal.pdf" });
		await exportCalibration(t);
		expect(vi.mocked(saveForExport).mock.calls[0][1]).toBe("calibracion-duplex.pdf");
		const [cmd, args] = vi.mocked(call).mock.calls[0] as unknown as [string, Args];
		expect(cmd).toBe("export_calibration");
		expect(args.path).toBe("/tmp/cal.pdf");
		expect(args.settings).toBe(useDeck.getState().deck?.settings);
		const texts = args.texts as { title: string; instructions: string[] };
		expect(texts.title).toBe("Hoja de calibración dúplex");
		expect(texts.instructions).toHaveLength(4);
		expect(useUi.getState().ultimaAccion).toBe("Hoja de calibración guardada");
		const { opciones: options } = lastToast();
		(options?.action as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("export_open", { path: "/tmp/cal.pdf" });
	});

	it("sin deck no hace nada", async () => {
		useDeck.setState({ deck: null });
		await exportCalibration(t);
		expect(saveForExport).not.toHaveBeenCalled();
	});
});

describe("en Android", () => {
	beforeEach(() => {
		mobilePlatform.movil = true;
	});

	const estimate = (files: number) => ({
		bytes: 1,
		images: 1,
		pages: 1,
		files,
		memory: 1,
		lowMemory: false,
	});

	it("un PDF en un solo fichero se guarda como PDF", async () => {
		rust(null, { export_estimate: estimate(1) });
		vi.mocked(saveForExport).mockResolvedValueOnce("content://docs/1");
		await askDestination(t);
		const [options, name] = vi.mocked(saveForExport).mock.calls[0];
		expect(name).toBe("Mi deck.pdf");
		expect(options.filters).toEqual([{ name: "PDF", extensions: ["pdf"] }]);
	});

	it("un PDF partido en trozos se guarda en un ZIP", async () => {
		rust(null, { export_estimate: estimate(3) });
		vi.mocked(saveForExport).mockResolvedValueOnce("content://docs/1");
		await askDestination(t);
		const [options, name] = vi.mocked(saveForExport).mock.calls[0];
		expect(name).toBe("Mi deck.zip");
		expect(options.filters).toEqual([{ name: "ZIP", extensions: ["zip"] }]);
	});

	it("al terminar ofrece compartir, sin ruta ni carpeta", async () => {
		rust({ result: outcome(["content://docs/1"]), error: null });
		await exportTo("content://docs/1", t);
		const { opciones: options } = lastToast();
		expect(options?.description).toBe("12 MB");
		expect(options?.cancel).toBeUndefined();
		const submitAction = options?.action as { label: string; onClick: () => void };
		expect(submitAction.label).toBe("Compartir");
		submitAction.onClick();
		expect(call).toHaveBeenLastCalledWith("file_share", { path: "content://docs/1" });
	});

	it("compartir el PDF exporta a la caché sin avisar de «guardado» y abre el selector", async () => {
		rust(
			{ result: outcome(["/cache/fichero/x/Mi deck.pdf"]), error: null },
			{
				export_estimate: estimate(1),
				file_temp: "/cache/fichero/x/Mi deck.pdf",
			},
		);
		await sharePdf(t);
		const calls = vi.mocked(call).mock.calls.map((c) => c[0]);
		expect(calls).toEqual(["export_estimate", "file_temp", "export_pdf", "file_share"]);
		expect(vi.mocked(call).mock.calls[1][1]).toEqual({ name: "Mi deck.pdf" });
		expect(toast.success).not.toHaveBeenCalled();
		expect(call).toHaveBeenLastCalledWith("file_share", {
			path: "/cache/fichero/x/Mi deck.pdf",
		});
	});

	it("compartir un PDF partido lo pide en ZIP", async () => {
		rust(
			{ result: outcome(["/cache/fichero/x/Mi deck.zip"]), error: null },
			{
				export_estimate: estimate(2),
				file_temp: "/cache/fichero/x/Mi deck.zip",
			},
		);
		await sharePdf(t);
		const pdf = vi.mocked(call).mock.calls.find((c) => c[0] === "export_pdf");
		expect(pdf?.[1]).toMatchObject({ path: "/cache/fichero/x/Mi deck.zip", zip: true });
	});

	it("compartir la lista escribe un .txt en la caché y lo comparte", async () => {
		rust(null, { file_temp: "/cache/fichero/y/Mi deck.txt" });
		await shareList();
		const [, write, share] = vi.mocked(call).mock.calls;
		expect(write[0]).toBe("deck_list_save");
		expect(write[1]).toMatchObject({ format: "texto", path: "/cache/fichero/y/Mi deck.txt" });
		expect(share).toEqual(["file_share", { path: "/cache/fichero/y/Mi deck.txt" }]);
	});

	it("compartir el deck exporta un .pbdeck a la caché y lo comparte", async () => {
		rust(null, { file_temp: "/cache/fichero/z/Mi deck.pbdeck" });
		await sharePackage();
		const commands = vi.mocked(call).mock.calls.map((c) => c[0]);
		expect(commands.slice(-3)).toEqual(["file_temp", "deck_export_package", "file_share"]);
	});

	it("la hoja de calibración también se comparte", async () => {
		vi.mocked(saveForExport).mockResolvedValueOnce("content://docs/cal");
		rust(null, { export_calibration: "content://docs/cal" });
		await exportCalibration(t);
		const { opciones: options } = lastToast();
		(options?.action as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("file_share", { path: "content://docs/cal" });
	});
});

describe("pideAviso", () => {
	it("avisa si pesa mucho o si no hay memoria libre", () => {
		expect(needsWarning({ bytes: WARNING_BYTES, lowMemory: false })).toBe(false);
		expect(needsWarning({ bytes: WARNING_BYTES + 1, lowMemory: false })).toBe(true);
		expect(needsWarning({ bytes: 10, lowMemory: true })).toBe(true);
	});
});
