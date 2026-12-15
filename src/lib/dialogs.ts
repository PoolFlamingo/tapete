import {
	type DialogFilter,
	type OpenDialogOptions,
	open,
	type SaveDialogOptions,
	save,
} from "@tauri-apps/plugin-dialog";
import type { FolderKind } from "@/bindings/FolderKind";
import { call } from "@/lib/ipc";
import { isMobile } from "@/lib/platform";

/**
 * **File dialogs that remember the folder.** The app keeps (in Rust) the last folder
 * something was imported from and the one something was exported to, separately, and each
 * dialog starts in its own.
 *
 * On **Android** the system pickers return a `content://` (without folder or extension):
 * nothing is remembered, `defaultPath` is only the proposed name, filters become MIME types
 * (Android does not know `.tapdeck` or `.ttf`) and there is no folder picker
 * (`chooseExportFolder` fails; PNGs come out in a ZIP). Rust (`file_access.rs`) knows how to
 * read and write those URIs.
 */

async function initialPath(kind: FolderKind, name?: string) {
	try {
		return (await call("folder_initial", { kind: kind, name: name ?? null })) ?? undefined;
	} catch {
		return name;
	}
}

/** Remembers the folder of `ruta` (also when dragging files into the app). */
export function remember(kind: FolderKind, path: string) {
	void call("folder_remember", { kind: kind, path: path }).catch(() => {});
}

// ── Filters on Android ───────────────────────────────────────────────────

/** The MIME types Android gives these extensions (several if there are variants). */
const MIME: Record<string, string[]> = {
	png: ["image/png"],
	jpg: ["image/jpeg"],
	jpeg: ["image/jpeg"],
	webp: ["image/webp"],
	tif: ["image/tiff"],
	tiff: ["image/tiff"],
	bmp: ["image/bmp"],
	pdf: ["application/pdf"],
	zip: ["application/zip", "application/x-zip-compressed"],
	txt: ["text/plain"],
};

/** What Android assigns to a file it does not know (`.tapdeck`, `.ttf`…). */
const UNKNOWN_MIME = "application/octet-stream";

/**
 * The filters of a picker for opening, on Android. If all extensions have a known type,
 * filter by type; if any does not (`.tapdeck`, `.ttf`, `.otf`), the file may come from any
 * provider with any type and filtering would hide it: everything is selectable.
 */
export function mobileOpenFilters(filters: DialogFilter[] | undefined): DialogFilter[] {
	const all = (filters ?? []).flatMap((f) => f.extensions.map((e) => e.toLowerCase()));
	if (all.length === 0 || all.some((e) => !MIME[e])) return [];
	return (filters ?? []).map((f) => ({
		name: f.name,
		extensions: [...new Set(f.extensions.flatMap((e) => MIME[e.toLowerCase()] ?? []))],
	}));
}

/**
 * The filter of a picker for saving, on Android: a single type (the first format's) and, if
 * it does not know it, the generic binary, with which Android keeps the name as is (without
 * appending an extension).
 */
export function mobileSaveFilters(filters: DialogFilter[] | undefined): DialogFilter[] {
	const f = filters?.[0];
	const ext = f?.extensions[0]?.toLowerCase();
	const mime = (ext ? MIME[ext]?.[0] : undefined) ?? UNKNOWN_MIME;
	return [{ name: f?.name ?? "", extensions: [mime] }];
}

// ── The dialogs ──────────────────────────────────────────────────────────

/** Open one or several files (or a folder) to import. */
export async function openForImport(
	options: Omit<OpenDialogOptions, "defaultPath">,
): Promise<string[] | null> {
	if (await isMobile()) {
		const r = await open({ ...options, filters: mobileOpenFilters(options.filters) });
		if (!r) return null;
		return Array.isArray(r) ? r : [r];
	}
	const r = await open({ ...options, defaultPath: await initialPath("import") });
	if (!r) return null;
	const paths = Array.isArray(r) ? r : [r];
	if (paths[0]) remember("import", paths[0]);
	return paths;
}

/** Choose where to export; `nombre` is the proposed file. */
export async function saveForExport(
	options: Omit<SaveDialogOptions, "defaultPath">,
	name: string,
): Promise<string | null> {
	if (await isMobile()) {
		return save({
			...options,
			filters: mobileSaveFilters(options.filters),
			defaultPath: name,
		});
	}
	const r = await save({ ...options, defaultPath: await initialPath("export", name) });
	if (r) remember("export", r);
	return r;
}

/**
 * Choose the folder to export to (loose images); remembers the folder. It does not exist on
 * Android (`FolderPickerNotImplemented`): there a ZIP is exported with `saveForExport`.
 */
export async function chooseExportFolder(): Promise<string | null> {
	if (await isMobile()) throw { code: "Unsupported", params: { detail: "folder" } };
	const r = await open({
		directory: true,
		multiple: false,
		defaultPath: await initialPath("export"),
	});
	const path = Array.isArray(r) ? r[0] : r;
	if (!path) return null;
	remember("export", path);
	return path;
}

/**
 * Where to export a batch of images with their per-language folders (`es/`, `en/`…): on
 * desktop, a folder; on Android, which has no folder picker, a ZIP with those same folders.
 * What it returns goes as is to `design_export_png`.
 */
export async function chooseImagesDestination(zip: {
	title: string;
	name: string;
}): Promise<string | null> {
	if (await isMobile()) {
		return saveForExport(
			{ title: zip.title, filters: [{ name: "ZIP", extensions: ["zip"] }] },
			zip.name,
		);
	}
	return chooseExportFolder();
}
