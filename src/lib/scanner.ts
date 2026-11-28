/**
 * **Leer un código QR con la cámara** (solo móvil). La única puerta al plugin
 * `tauri-plugin-barcode-scanner`, como `dialogos.ts` lo es del de los
 * diálogos: nadie más lo importa. En escritorio no hay cámara que valga para
 * esto —«Recibir» enseña el QR y el texto, y en el ordenador se pega el
 * texto—, así que `escanerDisponible()` es `false` y no se carga nada.
 */
import { isMobile } from "@/lib/platform";

export type ScanOutcome =
	/** Se leyó un QR: su texto. */
	| { tipo: "leido"; texto: string }
	/** La persona cerró el lector sin leer nada. */
	| { tipo: "cancelado" }
	/** No hay permiso de la cámara (y no se puede pedir otra vez desde aquí). */
	| { tipo: "sin-permiso" };

/** ¿Se puede escanear? Solo en Android e iOS. */
export function isScannerAvailable(): Promise<boolean> {
	return isMobile();
}

/** Pide la cámara si hace falta. `true`: se puede usar. */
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

/** Abre el lector de la cámara y espera un QR. */
export async function scanQr(): Promise<ScanOutcome> {
	if (!(await isMobile())) return { tipo: "cancelado" };
	const { scan, Format } = await import("@tauri-apps/plugin-barcode-scanner");
	if (!(await hasPermission())) return { tipo: "sin-permiso" };
	try {
		const r = await scan({ formats: [Format.QRCode], windowed: false });
		return r.content ? { tipo: "leido", texto: r.content } : { tipo: "cancelado" };
	} catch {
		// Cerrar el lector (o el «atrás») rechaza la promesa.
		return { tipo: "cancelado" };
	}
}

/** Los ajustes de la app en el móvil, para dar el permiso de la cámara a mano. */
export async function openCameraSettings(): Promise<void> {
	if (!(await isMobile())) return;
	try {
		const { openAppSettings } = await import("@tauri-apps/plugin-barcode-scanner");
		await openAppSettings();
	} catch {
		// Sin ajustes que abrir.
	}
}

/** Cierra el lector si está abierto (al cerrar el diálogo, por ejemplo). */
export async function cancelScan(): Promise<void> {
	if (!(await isMobile())) return;
	try {
		const { cancel } = await import("@tauri-apps/plugin-barcode-scanner");
		await cancel();
	} catch {
		// No había nada abierto.
	}
}
