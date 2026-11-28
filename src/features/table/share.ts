import { call } from "@/lib/ipc";
import { useIsMobile } from "@/lib/platform";

/**
 * **Copiar y compartir un texto** (el código o el enlace de una invitación).
 * Copiar vale en todas partes; «Compartir» (el selector de apps de Android,
 * `app_share_text`) solo en el móvil (`lib/plataforma.ts`).
 */

/** Copia al portapapeles; devuelve si pudo (algunas vistas web lo niegan sin un gesto). */
export async function copyText(text: string): Promise<boolean> {
	try {
		await navigator.clipboard.writeText(text);
		return true;
	} catch {
		return false;
	}
}

/** Manda el texto al selector de apps del sistema. Devuelve si pudo. */
export async function shareText(text: string): Promise<boolean> {
	try {
		await call("app_share_text", { text: text });
		return true;
	} catch {
		return false;
	}
}

/** ¿Se puede compartir un texto con otra app? Solo en el móvil. */
export function useCanShare(): boolean {
	return useIsMobile();
}
