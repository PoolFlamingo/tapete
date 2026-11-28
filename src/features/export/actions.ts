import { toast } from "sonner";
import type { Deck } from "@/bindings/Deck";
import type { ExportEstimate } from "@/bindings/ExportEstimate";
import type { ExportPhase } from "@/bindings/ExportPhase";
import type { ExportResult } from "@/bindings/ExportResult";
import {
	markForTranslation,
	readLanguage,
	standaloneTranslation,
} from "@/components/language-provider";
import type { T } from "@/features/decklist/actions";
import { visibleName } from "@/lib/deck-name";
import { saveForExport } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { isMobile } from "@/lib/platform";
import { saveNow, useDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { useUi } from "@/stores/ui-store";

const PHASES: Record<ExportPhase, string> = {
	prepare: markForTranslation("Preparando imágenes…"),
	compose: markForTranslation("Componiendo páginas…"),
	write: markForTranslation("Escribiendo el PDF…"),
};

/** Por encima de esto se avisa antes de exportar. */
export const WARNING_BYTES = 500 * 1024 * 1024;

/**
 * ¿Se avisa antes de exportar? Si pesa mucho o si el equipo no tiene memoria
 * libre para componerlo (`export_estimate` la mira: en un móvil con poca RAM el
 * sistema cierra la app).
 */
export function needsWarning(e: Pick<ExportEstimate, "bytes" | "lowMemory">): boolean {
	return e.bytes > WARNING_BYTES || e.lowMemory;
}

export function megabytes(b: number) {
	return `${Math.round(b / 1024 / 1024)} MB`;
}

/**
 * Un nombre de fichero sin caracteres que los sistemas no admiten. El de
 * fábrica («Untitled deck») sale en el idioma de ahora, como en pantalla.
 */
export function safeName(name: string, ext: string) {
	const base =
		visibleName(name, standaloneTranslation("Deck sin título"))
			.replace(/[\\/:*?"<>|]+/g, " ")
			.trim() || "deck";
	return `${base}.${ext}`;
}

/**
 * ¿Saldrá el PDF en varios ficheros (se parte cada N hojas)? En Android no se
 * puede escribir un fichero junto a otro, y los trozos van en un ZIP.
 */
export async function willBeSplit(deck: Deck): Promise<boolean> {
	try {
		return (await call("export_estimate", { deck })).files > 1;
	} catch {
		return false;
	}
}

/** Pide dónde guardar el PDF. `null` si se cancela. */
export async function askDestination(t: T): Promise<string | null> {
	const deck = useDeck.getState().deck;
	if (!deck) return null;
	if ((await isMobile()) && (await willBeSplit(deck))) {
		return saveForExport(
			{ title: t("Exportar PDF"), filters: [{ name: "ZIP", extensions: ["zip"] }] },
			safeName(deck.name, "zip"),
		);
	}
	return saveForExport(
		{ title: t("Exportar PDF"), filters: [{ name: "PDF", extensions: ["pdf"] }] },
		safeName(deck.name, "pdf"),
	);
}

/** Qué hacer además de exportar. */
export interface ExportOptions {
	/**
	 * Es un camino de la caché (`file_temp`) para compartir, no para
	 * guardar: no se saca el aviso de «guardado» y se abre el selector de apps.
	 */
	compartir?: boolean;
	/** Los trozos van en un ZIP aunque el destino sea un camino. */
	zip?: boolean;
}

/**
 * Exporta el deck tal como está en pantalla a `destino`. 🛑 Se manda la
 * instantánea del store, no lo que haya en la base: el autoguardado puede ir
 * por detrás.
 */
export async function exportTo(
	destination: string,
	t: T,
	options: ExportOptions = {},
): Promise<ExportResult | null> {
	const deck = useDeck.getState().deck;
	if (!deck) return null;
	const job = useJob.getState();
	if (job.actual) throw { code: "Busy", params: {} };
	job.empezar("exportar", t(PHASES.prepare));
	try {
		const { jobId, fin: end } = await runJob(
			"export://progress",
			"export://done",
			() =>
				call(
					"export_pdf",
					// `lang`: el idioma de la línea del margen de cada hoja («Hecho con Tapete…»).
					options.zip
						? { deck, path: destination, zip: true, lang: readLanguage() }
						: { deck, path: destination, lang: readLanguage() },
				),
			(p) => useJob.getState().avanzar(t(PHASES[p.phase]), p.done, p.total),
		);
		useJob.getState().setId(jobId);
		const d = await end;
		if (d.error) {
			if (d.error.code === "Cancelled") {
				useUi.getState().anunciar(t("Exportación cancelada"));
				return null;
			}
			throw d.error;
		}
		const r = d.result;
		if (r && !options.compartir) await notifyDone(r, t);
		return r;
	} finally {
		useJob.getState().terminar();
	}
}

/** Escribe en la caché lo que haga `escribir` con un camino y lo comparte. */
async function shareFromCache(
	name: string,
	write: (path: string) => Promise<unknown>,
): Promise<void> {
	const path = await call("file_temp", { name: name });
	await write(path);
	await call("file_share", { path: path });
}

/** «Compartir» la lista del deck como texto plano (solo móvil). */
export async function shareList(): Promise<void> {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	await shareFromCache(safeName(deck.name, "txt"), (path) =>
		call("deck_list_save", { deck, format: "texto", path }),
	);
}

/** «Compartir» el deck entero con sus imágenes, un `.pbdeck` (solo móvil). */
export async function sharePackage(): Promise<void> {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	await saveNow();
	await shareFromCache(safeName(deck.name, "pbdeck"), (path) =>
		call("deck_export_package", { id: deck.id, path }),
	);
}

/**
 * «Compartir» el PDF (solo móvil): se exporta a la caché y se abre el
 * selector de apps del sistema.
 */
export async function sharePdf(t: T): Promise<void> {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	// Con poca memoria, como al exportar: mejor avisar que dejar que el sistema cierre la app.
	const estimate = await call("export_estimate", { deck });
	if (estimate.lowMemory) {
		toast.warning(t("A tu equipo le queda poca memoria libre para esto: la app podría cerrarse."));
		return;
	}
	const split = estimate.files > 1;
	const path = await call("file_temp", {
		name: safeName(deck.name, split ? "zip" : "pdf"),
	});
	const r = await exportTo(path, t, { compartir: true, zip: split });
	if (r) await call("file_share", { path: path });
}

async function notifyDone(r: ExportResult, t: T) {
	const text =
		r.paths.length > 1
			? t("PDF guardado en {f} ficheros ({n} páginas)", { f: r.paths.length, n: r.pages })
			: t("PDF guardado ({n} páginas)", { n: r.pages });
	useUi.getState().anunciar(text);
	const path = r.paths[0];
	if (await isMobile()) {
		// Sin ruta que enseñar (es un `content://`), sin carpeta a la que ir y sin
		// «abrir» (Android abre con el visor que se elija al compartir).
		toast.success(text, {
			description: megabytes(r.bytes),
			duration: 12000,
			action: { label: t("Compartir"), onClick: () => void call("file_share", { path: path }) },
		});
		return;
	}
	toast.success(text, {
		description: `${megabytes(r.bytes)} · ${path}`,
		duration: 12000,
		action: { label: t("Abrir"), onClick: () => void call("export_open", { path: path }) },
		cancel: {
			label: t("Mostrar en carpeta"),
			onClick: () => void call("export_reveal", { path: path }),
		},
	});
}

/** La hoja de calibración dúplex, con los ajustes actuales. */
export async function exportCalibration(t: T) {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	const destination = await saveForExport(
		{ title: t("Hoja de calibración"), filters: [{ name: "PDF", extensions: ["pdf"] }] },
		safeName(t("calibracion-duplex"), "pdf"),
	);
	if (!destination) return;
	const path = await call("export_calibration", {
		settings: deck.settings,
		path: destination,
		texts: {
			title: t("Hoja de calibración dúplex"),
			instructions: [
				t("1. Imprime esta hoja a doble cara con los mismos ajustes que usarás para el deck."),
				t(
					"2. Mira la hoja a contraluz: cada cruz roja del reverso debería caer en el centro de su casilla.",
				),
				t("3. Mide con la regla cuánto se desvía cada fila (derecha y abajo, en positivo)."),
				t("4. En «Alinear filas», pulsa «Corregir con lo medido» y teclea esas medidas."),
			],
		},
	});
	useUi.getState().anunciar(t("Hoja de calibración guardada"));
	toast.success(t("Hoja de calibración guardada"), {
		action: (await isMobile())
			? { label: t("Compartir"), onClick: () => void call("file_share", { path: path }) }
			: { label: t("Abrir"), onClick: () => void call("export_open", { path: path }) },
	});
}
