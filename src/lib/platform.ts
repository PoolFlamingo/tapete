import { useEffect, useState } from "react";
import type { Platform } from "@/bindings/Platform";
import { call } from "@/lib/ipc";

/**
 * **En qué sistema corre la app**, de verdad (Rust lo sabe: `app_platform`),
 * no por el tamaño de la ventana: «solo en móvil» (Compartir, el selector de
 * ficheros de Android…) es Android o iOS, no una ventana estrecha ni una
 * pantalla táctil de portátil. Para decidir la disposición está
 * `useFormato()` (`lib/formato.ts`).
 */
let payload: Promise<Platform | null> | null = null;

export function getPlatform(): Promise<Platform | null> {
	payload ??= Promise.resolve()
		.then(() => call("app_platform"))
		.then((p) => p ?? null)
		.catch(() => null);
	return payload;
}

export function isMobilePlatform(p: Platform | null): boolean {
	return p === "android" || p === "ios";
}

/** ¿Es Android o iOS? (`false` fuera de Tauri.) */
export async function isMobile(): Promise<boolean> {
	return isMobilePlatform(await getPlatform());
}

/** Lo mismo, para pintar: `false` hasta que Rust contesta (un instante). */
export function useIsMobile(): boolean {
	const [mobile, setMobile] = useState(false);
	useEffect(() => {
		let alive = true;
		void isMobile().then((m) => {
			if (alive) setMobile(m);
		});
		return () => {
			alive = false;
		};
	}, []);
	return mobile;
}
