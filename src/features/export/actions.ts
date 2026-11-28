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
	prepare: markForTranslation("Preparing images…"),
	compose: markForTranslation("Composing pages…"),
	write: markForTranslation("Writing the PDF…"),
};

/** Above this, there is a warning before exporting. */
export const WARNING_BYTES = 500 * 1024 * 1024;

/**
 * Is there a warning before exporting? If it is very heavy or if the device has no free memory to
 * compose it (`export_estimate` checks it: on a phone with little RAM the system closes the app).
 */
export function needsWarning(e: Pick<ExportEstimate, "bytes" | "lowMemory">): boolean {
	return e.bytes > WARNING_BYTES || e.lowMemory;
}

export function megabytes(b: number) {
	return `${Math.round(b / 1024 / 1024)} MB`;
}

/**
 * A file name without characters that systems do not allow. The factory one (“Untitled deck”) comes
 * out in the current language, as on screen.
 */
export function safeName(name: string, ext: string) {
	const base =
		visibleName(name, standaloneTranslation("Untitled deck"))
			.replace(/[\\/:*?"<>|]+/g, " ")
			.trim() || "deck";
	return `${base}.${ext}`;
}

/**
 * Will the PDF come out in several files (it is split every N sheets)? On Android a file cannot be
 * written next to another one, and the pieces go in a ZIP.
 */
export async function willBeSplit(deck: Deck): Promise<boolean> {
	try {
		return (await call("export_estimate", { deck })).files > 1;
	} catch {
		return false;
	}
}

/** Asks where to save the PDF. `null` if cancelled. */
export async function askDestination(t: T): Promise<string | null> {
	const deck = useDeck.getState().deck;
	if (!deck) return null;
	if ((await isMobile()) && (await willBeSplit(deck))) {
		return saveForExport(
			{ title: t("Export PDF"), filters: [{ name: "ZIP", extensions: ["zip"] }] },
			safeName(deck.name, "zip"),
		);
	}
	return saveForExport(
		{ title: t("Export PDF"), filters: [{ name: "PDF", extensions: ["pdf"] }] },
		safeName(deck.name, "pdf"),
	);
}

/** What to do besides exporting. */
export interface ExportOptions {
	/**
	 * It is a cache path (`file_temp`) for sharing, not for saving: the “saved” notice is not shown
	 * and the app picker opens.
	 */
	compartir?: boolean;
	/** The pieces go in a ZIP even if the destination is a path. */
	zip?: boolean;
}

/**
 * Exports the deck as it is on screen to `destination`. 🛑 The store snapshot is sent, not what is
 * in the database: autosave may be lagging behind.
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
					// `lang`: the language of the margin line of each sheet (“Made with Tapete…”).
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
				useUi.getState().anunciar(t("Export cancelled"));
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

/** Writes to the cache whatever `write` does with a path and shares it. */
async function shareFromCache(
	name: string,
	write: (path: string) => Promise<unknown>,
): Promise<void> {
	const path = await call("file_temp", { name: name });
	await write(path);
	await call("file_share", { path: path });
}

/** “Share” the deck list as plain text (mobile only). */
export async function shareList(): Promise<void> {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	await shareFromCache(safeName(deck.name, "txt"), (path) =>
		call("deck_list_save", { deck, format: "texto", path }),
	);
}

/** “Share” the whole deck with its images, a `.pbdeck` (mobile only). */
export async function sharePackage(): Promise<void> {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	await saveNow();
	await shareFromCache(safeName(deck.name, "pbdeck"), (path) =>
		call("deck_export_package", { id: deck.id, path }),
	);
}

/** “Share” the PDF (mobile only): it is exported to the cache and the system app picker opens. */
export async function sharePdf(t: T): Promise<void> {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	// With little memory, as when exporting: better to warn than to let the system close the app.
	const estimate = await call("export_estimate", { deck });
	if (estimate.lowMemory) {
		toast.warning(t("Your device is low on free memory for this: the app might close."));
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
			? t("PDF saved in {f} files ({n} pages)", { f: r.paths.length, n: r.pages })
			: t("PDF saved ({n} pages)", { n: r.pages });
	useUi.getState().anunciar(text);
	const path = r.paths[0];
	if (await isMobile()) {
		// No path to show (it is a `content://`), no folder to go to and no “open” (Android opens with
		// the viewer chosen when sharing).
		toast.success(text, {
			description: megabytes(r.bytes),
			duration: 12000,
			action: { label: t("Share"), onClick: () => void call("file_share", { path: path }) },
		});
		return;
	}
	toast.success(text, {
		description: `${megabytes(r.bytes)} · ${path}`,
		duration: 12000,
		action: { label: t("Open"), onClick: () => void call("export_open", { path: path }) },
		cancel: {
			label: t("Show in folder"),
			onClick: () => void call("export_reveal", { path: path }),
		},
	});
}

/** The duplex calibration sheet, with the current settings. */
export async function exportCalibration(t: T) {
	const deck = useDeck.getState().deck;
	if (!deck) return;
	const destination = await saveForExport(
		{ title: t("Calibration sheet"), filters: [{ name: "PDF", extensions: ["pdf"] }] },
		safeName(t("duplex-calibration"), "pdf"),
	);
	if (!destination) return;
	const path = await call("export_calibration", {
		settings: deck.settings,
		path: destination,
		texts: {
			title: t("Duplex calibration sheet"),
			instructions: [
				t("1. Print this sheet double-sided with the same settings you'll use for the deck."),
				t(
					"2. Hold the sheet up to the light: each red cross on the back should land in the centre of its slot.",
				),
				t("3. Use the ruler to measure how far each row is off (right and down are positive)."),
				t("4. In “Align rows”, click “Correct with measurements” and type them in."),
			],
		},
	});
	useUi.getState().anunciar(t("Calibration sheet saved"));
	toast.success(t("Calibration sheet saved"), {
		action: (await isMobile())
			? { label: t("Share"), onClick: () => void call("file_share", { path: path }) }
			: { label: t("Open"), onClick: () => void call("export_open", { path: path }) },
	});
}
