import { useEffect, useState } from "react";
import type { Platform } from "@/bindings/Platform";
import { call } from "@/lib/ipc";

/**
 * **What system the app runs on**, for real (Rust knows it: `app_platform`), not by window
 * size: “mobile only” (Share, Android's file picker…) means Android or iOS, not a narrow
 * window or a laptop touch screen. To decide the layout there is `useFormFactor()`
 * (`lib/form-factor.ts`).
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

/** Is it Android or iOS? (`false` outside Tauri.) */
export async function isMobile(): Promise<boolean> {
	return isMobilePlatform(await getPlatform());
}

/** The same, for rendering: `false` until Rust answers (an instant). */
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
