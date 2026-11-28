import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Deck } from "@/bindings/Deck";
import type { ExportResult } from "@/bindings/ExportResult";

/** Fake Rust events: `on` subscribes and `emitir` dispatches. */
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

/** Fake Rust: `export_pdf` returns id 9 and then sends phases and the end. */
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

/** The options of the last `toast.success`. */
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

describe("megabytes and safeName", () => {
	it("megabytes rounds to whole MB", () => {
		expect(megabytes(0)).toBe("0 MB");
		expect(megabytes(1.4 * 1024 * 1024)).toBe("1 MB");
		expect(megabytes(1.5 * 1024 * 1024)).toBe("2 MB");
		expect(megabytes(WARNING_BYTES)).toBe("500 MB");
	});

	it("safeName removes what systems do not allow", () => {
		expect(safeName("Mi deck", "pdf")).toBe("Mi deck.pdf");
		expect(safeName('a/b\\c:d*e?f"g<h>i|j', "pdf")).toBe("a b c d e f g h i j.pdf");
		expect(safeName("a//b", "pdf")).toBe("a b.pdf");
		expect(safeName("  Atraxa  ", "png")).toBe("Atraxa.png");
	});

	it("safeName with an empty or symbols-only name uses “deck”", () => {
		expect(safeName("", "pdf")).toBe("deck.pdf");
		expect(safeName("   ", "pdf")).toBe("deck.pdf");
		expect(safeName("///", "pdf")).toBe("deck.pdf");
	});

	it("safeName keeps the accents and the ñ", () => {
		expect(safeName("Niño Ñandú", "pdf")).toBe("Niño Ñandú.pdf");
	});
});

describe("askDestination", () => {
	it("suggests the clean deck name and returns the chosen path", async () => {
		load("Elfos: v2");
		vi.mocked(saveForExport).mockResolvedValueOnce("/tmp/x.pdf");
		await expect(askDestination(t)).resolves.toBe("/tmp/x.pdf");
		const [options, name] = vi.mocked(saveForExport).mock.calls[0];
		expect(name).toBe("Elfos  v2.pdf");
		expect(options.filters).toEqual([{ name: "PDF", extensions: ["pdf"] }]);
	});

	it("with no deck it does not open the dialog", async () => {
		useDeck.setState({ deck: null });
		await expect(askDestination(t)).resolves.toBeNull();
		expect(saveForExport).not.toHaveBeenCalled();
	});
});

describe("exportTo", () => {
	it("sends the store snapshot, not what is saved", async () => {
		rust({ result: outcome(["/tmp/a.pdf"]), error: null });
		const deck = useDeck.getState().deck;
		await exportTo("/tmp/a.pdf", t);
		expect(call).toHaveBeenCalledWith("export_pdf", { deck, path: "/tmp/a.pdf", lang: "en" });
	});

	it("when done it announces it and offers to open it or show it in the folder", async () => {
		rust({ result: outcome(["/tmp/a.pdf"]), error: null });
		const r = await exportTo("/tmp/a.pdf", t);
		expect(r?.pages).toBe(6);
		expect(useUi.getState().ultimaAccion).toBe("PDF saved (6 pages)");
		const { texto: text, opciones: options } = lastToast();
		expect(text).toBe("PDF saved (6 pages)");
		expect(options?.description).toBe("12 MB · /tmp/a.pdf");
		(options?.action as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("export_open", { path: "/tmp/a.pdf" });
		(options?.cancel as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("export_reveal", { path: "/tmp/a.pdf" });
		expect(useJob.getState().actual).toBeNull();
	});

	it("split into several files it says so and opens the first one", async () => {
		rust({ result: outcome(["/tmp/a-1.pdf", "/tmp/a-2.pdf"], 40), error: null });
		await exportTo("/tmp/a.pdf", t);
		expect(useUi.getState().ultimaAccion).toBe("PDF saved in 2 files (40 pages)");
		expect(lastToast().opciones?.description).toBe("12 MB · /tmp/a-1.pdf");
	});

	it("goes through the three phases", async () => {
		const phases: (string | undefined)[] = [];
		const unlisten = useJob.subscribe((s) => phases.push(s.actual?.fase));
		rust({ result: outcome(["/tmp/a.pdf"]), error: null });
		await exportTo("/tmp/a.pdf", t);
		unlisten();
		expect(phases).toEqual(
			expect.arrayContaining(["Preparing images…", "Composing pages…", "Writing the PDF…"]),
		);
	});

	it("cancelled: announces it, returns null and does not show the done notice", async () => {
		rust({ result: null, error: { code: "Cancelled", params: {} } });
		await expect(exportTo("/tmp/a.pdf", t)).resolves.toBeNull();
		expect(useUi.getState().ultimaAccion).toBe("Export cancelled");
		expect(toast.success).not.toHaveBeenCalled();
		expect(useJob.getState().actual).toBeNull();
	});

	it("a Rust error is thrown and the job is closed", async () => {
		rust({ result: null, error: { code: "Io", params: { ruta: "/x" } } });
		await expect(exportTo("/tmp/a.pdf", t)).rejects.toEqual({
			code: "Io",
			params: { ruta: "/x" },
		});
		expect(useJob.getState().actual).toBeNull();
	});

	it("if it never gets started, it is closed too", async () => {
		rust(null);
		await expect(exportTo("/tmp/a.pdf", t)).rejects.toEqual({ code: "Io", params: {} });
		expect(useJob.getState().actual).toBeNull();
	});

	it("with another job running it fails with Busy", async () => {
		useJob.getState().empezar("resolver", "x");
		await expect(exportTo("/tmp/a.pdf", t)).rejects.toEqual({ code: "Busy", params: {} });
		expect(useJob.getState().actual?.tipo).toBe("resolver");
		expect(call).not.toHaveBeenCalled();
	});

	it("with no deck it returns null without starting anything", async () => {
		useDeck.setState({ deck: null });
		await expect(exportTo("/tmp/a.pdf", t)).resolves.toBeNull();
		expect(useJob.getState().actual).toBeNull();
	});

	it("with no result and no error (should not happen) returns null without notifying", async () => {
		rust({ result: null, error: null });
		await expect(exportTo("/tmp/a.pdf", t)).resolves.toBeNull();
		expect(toast.success).not.toHaveBeenCalled();
	});
});

describe("exportCalibration", () => {
	it("if the dialog is cancelled it does not call Rust", async () => {
		vi.mocked(saveForExport).mockResolvedValueOnce(null);
		await exportCalibration(t);
		expect(call).not.toHaveBeenCalled();
	});

	it("sends the deck settings and the already translated texts", async () => {
		vi.mocked(saveForExport).mockResolvedValueOnce("/tmp/cal.pdf");
		rust(null, { export_calibration: "/tmp/cal.pdf" });
		await exportCalibration(t);
		expect(vi.mocked(saveForExport).mock.calls[0][1]).toBe("duplex-calibration.pdf");
		const [cmd, args] = vi.mocked(call).mock.calls[0] as unknown as [string, Args];
		expect(cmd).toBe("export_calibration");
		expect(args.path).toBe("/tmp/cal.pdf");
		expect(args.settings).toBe(useDeck.getState().deck?.settings);
		const texts = args.texts as { title: string; instructions: string[] };
		expect(texts.title).toBe("Duplex calibration sheet");
		expect(texts.instructions).toHaveLength(4);
		expect(useUi.getState().ultimaAccion).toBe("Calibration sheet saved");
		const { opciones: options } = lastToast();
		(options?.action as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("export_open", { path: "/tmp/cal.pdf" });
	});

	it("with no deck it does nothing", async () => {
		useDeck.setState({ deck: null });
		await exportCalibration(t);
		expect(saveForExport).not.toHaveBeenCalled();
	});
});

describe("on Android", () => {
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

	it("a PDF in a single file is saved as PDF", async () => {
		rust(null, { export_estimate: estimate(1) });
		vi.mocked(saveForExport).mockResolvedValueOnce("content://docs/1");
		await askDestination(t);
		const [options, name] = vi.mocked(saveForExport).mock.calls[0];
		expect(name).toBe("Mi deck.pdf");
		expect(options.filters).toEqual([{ name: "PDF", extensions: ["pdf"] }]);
	});

	it("a PDF split into pieces is saved in a ZIP", async () => {
		rust(null, { export_estimate: estimate(3) });
		vi.mocked(saveForExport).mockResolvedValueOnce("content://docs/1");
		await askDestination(t);
		const [options, name] = vi.mocked(saveForExport).mock.calls[0];
		expect(name).toBe("Mi deck.zip");
		expect(options.filters).toEqual([{ name: "ZIP", extensions: ["zip"] }]);
	});

	it("when done it offers to share, with no path or folder", async () => {
		rust({ result: outcome(["content://docs/1"]), error: null });
		await exportTo("content://docs/1", t);
		const { opciones: options } = lastToast();
		expect(options?.description).toBe("12 MB");
		expect(options?.cancel).toBeUndefined();
		const submitAction = options?.action as { label: string; onClick: () => void };
		expect(submitAction.label).toBe("Share");
		submitAction.onClick();
		expect(call).toHaveBeenLastCalledWith("file_share", { path: "content://docs/1" });
	});

	it("sharing the PDF exports to the cache without saying “saved” and opens the picker", async () => {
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

	it("sharing a split PDF asks for it as a ZIP", async () => {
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

	it("sharing the list writes a .txt to the cache and shares it", async () => {
		rust(null, { file_temp: "/cache/fichero/y/Mi deck.txt" });
		await shareList();
		const [, write, share] = vi.mocked(call).mock.calls;
		expect(write[0]).toBe("deck_list_save");
		expect(write[1]).toMatchObject({ format: "texto", path: "/cache/fichero/y/Mi deck.txt" });
		expect(share).toEqual(["file_share", { path: "/cache/fichero/y/Mi deck.txt" }]);
	});

	it("sharing the deck exports a .pbdeck to the cache and shares it", async () => {
		rust(null, { file_temp: "/cache/fichero/z/Mi deck.pbdeck" });
		await sharePackage();
		const commands = vi.mocked(call).mock.calls.map((c) => c[0]);
		expect(commands.slice(-3)).toEqual(["file_temp", "deck_export_package", "file_share"]);
	});

	it("the calibration sheet is shared too", async () => {
		vi.mocked(saveForExport).mockResolvedValueOnce("content://docs/cal");
		rust(null, { export_calibration: "content://docs/cal" });
		await exportCalibration(t);
		const { opciones: options } = lastToast();
		(options?.action as { onClick: () => void }).onClick();
		expect(call).toHaveBeenLastCalledWith("file_share", { path: "content://docs/cal" });
	});
});

describe("needsWarning", () => {
	it("warns if it is very heavy or if there is no free memory", () => {
		expect(needsWarning({ bytes: WARNING_BYTES, lowMemory: false })).toBe(false);
		expect(needsWarning({ bytes: WARNING_BYTES + 1, lowMemory: false })).toBe(true);
		expect(needsWarning({ bytes: 10, lowMemory: true })).toBe(true);
	});
});
