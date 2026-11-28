import { beforeEach, describe, expect, it, vi } from "vitest";

const calls: { cmd: string; args: Record<string, unknown> }[] = [];
let folder: string | null = "/inicio";
let initialFails = false;
let rememberFails = false;
vi.mock("@/lib/ipc", () => ({
	call: vi.fn(async (cmd: string, args: Record<string, unknown>) => {
		calls.push({ cmd, args });
		if (cmd === "folder_initial") {
			if (initialFails) throw { code: "Db", params: {} };
			return folder;
		}
		if (cmd === "folder_remember" && rememberFails) throw { code: "Db", params: {} };
		return null;
	}),
}));

let mobile = false;
vi.mock("@/lib/platform", () => ({ isMobile: async () => mobile }));

let openResponse: string | string[] | null = null;
let saveResponse: string | null = null;
const open = vi.fn(async (_o: unknown) => openResponse);
const save = vi.fn(async (_o: unknown) => saveResponse);
vi.mock("@tauri-apps/plugin-dialog", () => ({
	open: (o: unknown) => open(o),
	save: (o: unknown) => save(o),
}));

import {
	chooseExportFolder,
	chooseImagesDestination,
	mobileOpenFilters,
	mobileSaveFilters,
	openForImport,
	remember,
	saveForExport,
} from "@/lib/dialogs";

const remembered = () => calls.filter((l) => l.cmd === "folder_remember").map((l) => l.args);

describe("file dialogs", () => {
	beforeEach(() => {
		calls.length = 0;
		folder = "/inicio";
		initialFails = false;
		rememberFails = false;
		mobile = false;
		openResponse = null;
		saveResponse = null;
		open.mockClear();
		save.mockClear();
	});

	it("import starts in the import folder and remembers the first path", async () => {
		openResponse = ["/a/uno.png", "/a/dos.png"];
		const r = await openForImport({ multiple: true });
		expect(r).toEqual(["/a/uno.png", "/a/dos.png"]);
		expect(calls[0]).toEqual({
			cmd: "folder_initial",
			args: { kind: "importar", name: null },
		});
		expect(open).toHaveBeenCalledWith({ multiple: true, defaultPath: "/inicio" });
		expect(remembered()).toEqual([{ kind: "importar", path: "/a/uno.png" }]);
	});

	it("import with a single path returns it in a list", async () => {
		openResponse = "/a/lista.txt";
		expect(await openForImport({})).toEqual(["/a/lista.txt"]);
	});

	it("if cancelled it returns nothing and remembers nothing", async () => {
		openResponse = null;
		expect(await openForImport({})).toBeNull();
		saveResponse = null;
		expect(await saveForExport({}, "deck.pdf")).toBeNull();
		openResponse = null;
		expect(await chooseExportFolder()).toBeNull();
		expect(remembered()).toEqual([]);
	});

	it("an empty list remembers nothing", async () => {
		openResponse = [];
		expect(await openForImport({})).toEqual([]);
		expect(remembered()).toEqual([]);
	});

	it("without a saved folder the dialog starts wherever the system wants", async () => {
		folder = null;
		openResponse = "/x.png";
		await openForImport({});
		expect(open).toHaveBeenCalledWith({ defaultPath: undefined });
	});

	it("export proposes the name in the export folder and remembers it", async () => {
		folder = "/salida/deck.pdf";
		saveResponse = "/otra/deck.pdf";
		const r = await saveForExport({ filters: [] }, "deck.pdf");
		expect(r).toBe("/otra/deck.pdf");
		expect(calls[0].args).toEqual({ kind: "exportar", name: "deck.pdf" });
		expect(save).toHaveBeenCalledWith({ filters: [], defaultPath: "/salida/deck.pdf" });
		expect(remembered()).toEqual([{ kind: "exportar", path: "/otra/deck.pdf" }]);
	});

	it("if Rust does not answer, export proposes at least the name", async () => {
		initialFails = true;
		saveResponse = "/x.pdf";
		await saveForExport({}, "mi deck.pdf");
		expect(save).toHaveBeenCalledWith({ defaultPath: "mi deck.pdf" });
	});

	it("choosing a folder asks for a directory and remembers the chosen one", async () => {
		openResponse = ["/png"];
		expect(await chooseExportFolder()).toBe("/png");
		expect(open).toHaveBeenCalledWith({
			directory: true,
			multiple: false,
			defaultPath: "/inicio",
		});
		expect(remembered()).toEqual([{ kind: "exportar", path: "/png" }]);
	});

	it("remembering does not break if Rust fails", async () => {
		rememberFails = true;
		expect(() => remember("importar", "/a")).not.toThrow();
		await Promise.resolve();
		expect(remembered()).toEqual([{ kind: "importar", path: "/a" }]);
	});

	describe("on Android", () => {
		beforeEach(() => {
			mobile = true;
		});

		it("import neither asks for nor remembers folders and returns the content:// ones", async () => {
			openResponse = ["content://docs/1", "content://docs/2"];
			const r = await openForImport({
				multiple: true,
				filters: [{ name: "Imágenes", extensions: ["png", "jpg"] }],
			});
			expect(r).toEqual(["content://docs/1", "content://docs/2"]);
			expect(calls).toEqual([]);
			expect(open).toHaveBeenCalledWith({
				multiple: true,
				filters: [{ name: "Imágenes", extensions: ["image/png", "image/jpeg"] }],
			});
		});

		it("export proposes only the name, with the format's type, and remembers nothing", async () => {
			saveResponse = "content://docs/9";
			const r = await saveForExport(
				{ title: "x", filters: [{ name: "PDF", extensions: ["pdf"] }] },
				"deck.pdf",
			);
			expect(r).toBe("content://docs/9");
			expect(calls).toEqual([]);
			expect(save).toHaveBeenCalledWith({
				title: "x",
				filters: [{ name: "PDF", extensions: ["application/pdf"] }],
				defaultPath: "deck.pdf",
			});
		});

		it("choosing a folder does not exist", async () => {
			await expect(chooseExportFolder()).rejects.toMatchObject({ code: "Unsupported" });
			expect(open).not.toHaveBeenCalled();
		});

		it("images with per-language folders come out as a ZIP", async () => {
			saveResponse = "content://docs/zip";
			const r = await chooseImagesDestination({ titulo: "PNG", nombre: "deck.zip" });
			expect(r).toBe("content://docs/zip");
			expect(save).toHaveBeenCalledWith({
				title: "PNG",
				filters: [{ name: "ZIP", extensions: ["application/zip"] }],
				defaultPath: "deck.zip",
			});
		});
	});

	it("on desktop images come out in a folder", async () => {
		openResponse = ["/png"];
		expect(await chooseImagesDestination({ titulo: "PNG", nombre: "deck.zip" })).toBe("/png");
		expect(save).not.toHaveBeenCalled();
	});
});

describe("Android filters", () => {
	it("to open: with a format of unknown type nothing is filtered", () => {
		expect(mobileOpenFilters([{ name: "Tapete", extensions: ["pbdeck"] }])).toEqual([]);
		expect(mobileOpenFilters([{ name: "Letras", extensions: ["ttf", "otf"] }])).toEqual([]);
		expect(mobileOpenFilters(undefined)).toEqual([]);
	});

	it("to open: known ones become types, without duplicates, and a zip accepts both of its types", () => {
		expect(
			mobileOpenFilters([{ name: "Imágenes", extensions: ["jpg", "JPEG", "png", "webp"] }]),
		).toEqual([{ name: "Imágenes", extensions: ["image/jpeg", "image/png", "image/webp"] }]);
		expect(mobileOpenFilters([{ name: "Pack", extensions: ["zip"] }])).toEqual([
			{ name: "Pack", extensions: ["application/zip", "application/x-zip-compressed"] },
		]);
	});

	it("to save: a single type and, if unknown, the generic binary", () => {
		expect(mobileSaveFilters([{ name: "ZIP", extensions: ["zip"] }])).toEqual([
			{ name: "ZIP", extensions: ["application/zip"] },
		]);
		expect(mobileSaveFilters([{ name: "Tapete", extensions: ["pbdeck"] }])).toEqual([
			{ name: "Tapete", extensions: ["application/octet-stream"] },
		]);
		expect(mobileSaveFilters(undefined)).toEqual([
			{ name: "", extensions: ["application/octet-stream"] },
		]);
	});
});
