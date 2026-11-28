import { call } from "@/lib/ipc";
import { useIsMobile } from "@/lib/platform";

/**
 * **Copying and sharing a text** (an invitation's code or link). Copying works
 * everywhere; "Share" (Android's app chooser, `app_share_text`) only on mobile
 * (`lib/platform.ts`).
 */

/** Copies to the clipboard; returns whether it could (some web views deny it without a gesture). */
export async function copyText(text: string): Promise<boolean> {
	try {
		await navigator.clipboard.writeText(text);
		return true;
	} catch {
		return false;
	}
}

/** Sends the text to the system's app chooser. Returns whether it could. */
export async function shareText(text: string): Promise<boolean> {
	try {
		await call("app_share_text", { text: text });
		return true;
	} catch {
		return false;
	}
}

/** Can a text be shared with another app? Only on mobile. */
export function useCanShare(): boolean {
	return useIsMobile();
}
