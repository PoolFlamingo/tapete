/**
 * **Reading a QR code with the camera** (mobile only). The only door to the
 * `tauri-plugin-barcode-scanner` plugin, as `dialogs.ts` is for the dialogs one: nobody else
 * imports it. On desktop there is no camera that works for this —“Receive” shows the QR and
 * the text, and on the computer you paste the text—, so `isScannerAvailable()` is `false` and
 * nothing is loaded.
 */
import { isMobile } from "@/lib/platform";

export type ScanOutcome =
	/** A QR was read: its text. */
	| { tipo: "leido"; texto: string }
	/** The person closed the reader without reading anything. */
	| { tipo: "cancelado" }
	/** There is no camera permission (and it cannot be requested again from here). */
	| { tipo: "sin-permiso" };

/** Can you scan? Only on Android and iOS. */
export function isScannerAvailable(): Promise<boolean> {
	return isMobile();
}

/** Asks for the camera if needed. `true`: it can be used. */
async function hasPermission(): Promise<boolean> {
	const { checkPermissions, requestPermissions } = await import(
		"@tauri-apps/plugin-barcode-scanner"
	);
	let state: string = await checkPermissions();
	if (state === "prompt" || state === "prompt-with-rationale") {
		state = await requestPermissions();
	}
	return state === "granted";
}

/** Opens the camera reader and waits for a QR. */
export async function scanQr(): Promise<ScanOutcome> {
	if (!(await isMobile())) return { tipo: "cancelado" };
	const { scan, Format } = await import("@tauri-apps/plugin-barcode-scanner");
	if (!(await hasPermission())) return { tipo: "sin-permiso" };
	try {
		const r = await scan({ formats: [Format.QRCode], windowed: false });
		return r.content ? { tipo: "leido", texto: r.content } : { tipo: "cancelado" };
	} catch {
		// Closing the reader (or “back”) rejects the promise.
		return { tipo: "cancelado" };
	}
}

/** The app's settings on the phone, to grant the camera permission by hand. */
export async function openCameraSettings(): Promise<void> {
	if (!(await isMobile())) return;
	try {
		const { openAppSettings } = await import("@tauri-apps/plugin-barcode-scanner");
		await openAppSettings();
	} catch {
		// No settings to open.
	}
}

/** Closes the reader if open (when closing the dialog, for example). */
export async function cancelScan(): Promise<void> {
	if (!(await isMobile())) return;
	try {
		const { cancel } = await import("@tauri-apps/plugin-barcode-scanner");
		await cancel();
	} catch {
		// Nothing was open.
	}
}
