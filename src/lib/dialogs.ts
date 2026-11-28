import {
	type DialogFilter,
	type OpenDialogOptions,
	open,
	type SaveDialogOptions,
	save,
} from "@tauri-apps/plugin-dialog";
import { call } from "@/lib/ipc";
import { isMobile } from "@/lib/platform";

/**
 * **Diálogos de ficheros que recuerdan la carpeta.** La app guarda (en Rust)
 * la última carpeta desde la que se importó algo y aquella en la que se
 * exportó, por separado, y cada diálogo empieza en la que le toca.
 *
 * En **Android** los selectores del sistema devuelven un `content://` (sin
 * carpeta ni extensión): no se recuerda nada, `defaultPath` es solo el nombre
 * propuesto, los filtros pasan a tipos MIME (Android no conoce `.pbdeck` ni
 * `.ttf`) y no hay selector de carpetas (`elegirCarpetaParaExportar` falla;
 * los PNG salen en un ZIP). Rust (`fichero.rs`) sabe leer y escribir esas URI.
 */

async function initialPath(kind: "importar" | "exportar", name?: string) {
	try {
		return (await call("folder_initial", { kind: kind, name: name ?? null })) ?? undefined;
	} catch {
		return name;
	}
}

/** Recuerda la carpeta de `ruta` (también al arrastrar ficheros a la app). */
export function remember(kind: "importar" | "exportar", path: string) {
	void call("folder_remember", { kind: kind, path: path }).catch(() => {});
}

// ── Filtros en Android ───────────────────────────────────────────────────

/** Los tipos MIME que Android da a estas extensiones (varios si hay variantes). */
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

/** Lo que Android pone a un fichero que no conoce (`.pbdeck`, `.ttf`…). */
const UNKNOWN_MIME = "application/octet-stream";

/**
 * Los filtros de un selector para abrir, en Android. Si todas las extensiones
 * tienen tipo conocido se filtra por tipo; si alguna no (`.pbdeck`, `.ttf`,
 * `.otf`), el fichero puede venir de cualquier proveedor con cualquier tipo y
 * filtrar lo escondería: se deja elegir entre todos.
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
 * El filtro de un selector para guardar, en Android: un solo tipo (el del
 * primer formato) y, si no lo conoce, el binario genérico, con el que Android
 * respeta el nombre tal cual (sin pegarle una extensión).
 */
export function mobileSaveFilters(filters: DialogFilter[] | undefined): DialogFilter[] {
	const f = filters?.[0];
	const ext = f?.extensions[0]?.toLowerCase();
	const mime = (ext ? MIME[ext]?.[0] : undefined) ?? UNKNOWN_MIME;
	return [{ name: f?.name ?? "", extensions: [mime] }];
}

// ── Los diálogos ─────────────────────────────────────────────────────────

/** Abrir uno o varios ficheros (o una carpeta) para importar. */
export async function openForImport(
	options: Omit<OpenDialogOptions, "defaultPath">,
): Promise<string[] | null> {
	if (await isMobile()) {
		const r = await open({ ...options, filters: mobileOpenFilters(options.filters) });
		if (!r) return null;
		return Array.isArray(r) ? r : [r];
	}
	const r = await open({ ...options, defaultPath: await initialPath("importar") });
	if (!r) return null;
	const paths = Array.isArray(r) ? r : [r];
	if (paths[0]) remember("importar", paths[0]);
	return paths;
}

/** Elegir dónde exportar; `nombre` es el fichero propuesto. */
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
	const r = await save({ ...options, defaultPath: await initialPath("exportar", name) });
	if (r) remember("exportar", r);
	return r;
}

/**
 * Elegir la carpeta donde exportar (imágenes sueltas); recuerda la carpeta.
 * No existe en Android (`FolderPickerNotImplemented`): ahí se exporta un ZIP
 * con `guardarParaExportar`.
 */
export async function chooseExportFolder(): Promise<string | null> {
	if (await isMobile()) throw { code: "Unsupported", params: { detalle: "carpeta" } };
	const r = await open({
		directory: true,
		multiple: false,
		defaultPath: await initialPath("exportar"),
	});
	const path = Array.isArray(r) ? r[0] : r;
	if (!path) return null;
	remember("exportar", path);
	return path;
}

/**
 * Dónde exportar un montón de imágenes con sus carpetas por idioma
 * (`es/`, `en/`…): en escritorio, una carpeta; en Android, que no tiene
 * selector de carpetas, un ZIP con esas mismas carpetas. Lo que devuelve va
 * tal cual a `design_export_png`.
 */
export async function chooseImagesDestination(zip: {
	titulo: string;
	nombre: string;
}): Promise<string | null> {
	if (await isMobile()) {
		return saveForExport(
			{ title: zip.titulo, filters: [{ name: "ZIP", extensions: ["zip"] }] },
			zip.nombre,
		);
	}
	return chooseExportFolder();
}
