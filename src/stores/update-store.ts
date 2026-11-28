import { create } from "zustand";
import type { UpdateInfo } from "@/bindings/UpdateInfo";
import { call, on } from "@/lib/ipc";
import { saveNow } from "@/stores/deck-store";
import { useTable } from "@/stores/table-store";

/**
 * **The app update**: which step it is at. Rust does the work (`src-tauri/src/updater.rs`);
 * this only remembers it for Settings, the startup notice and the top bar button.
 */
type Step =
	| "idle"
	| "checking"
	| "up-to-date"
	| "available"
	| "downloading"
	| "ready"
	| "installing";

type UpdateStore = {
	/** `null` until Rust is asked; `false` in development. */
	supported: boolean | null;
	current: string | null;
	/**
	 * Android: the system installer installs it, which asks for confirmation and relaunches the
	 * app (there is no «restart»): the texts change.
	 */
	systemInstalls: boolean;
	step: Step;
	info: UpdateInfo | null;
	/** 0–100 while downloading; `null` if the size is unknown. */
	progress: number | null;
	/** The last error (an `AppError`), until the next attempt. */
	error: unknown;
	/**
	 * Installation was requested with the table open: it will install on leaving it
	 * (`useUpdateNotices` launches it). Restarting mid-game would cut it off, and online, for
	 * everyone.
	 */
	onLeaveTable: boolean;
	/** Asks Rust whether this computer can update (once). */
	start: () => Promise<boolean>;
	/** Looks for a new version; returns the one found. */
	search: () => Promise<UpdateInfo | null>;
	/** Downloads the one found; `true` if it is ready to install. */
	download: () => Promise<boolean>;
	/**
	 * Saves the deck, installs and restarts (on Android, opens the system installer and the step
	 * goes back to «ready» in case it is cancelled). Throws the error if it fails. With the table
	 * open it does not install: it leaves it for when you leave it.
	 */
	install: () => Promise<void>;
};

const BUSY_STEPS: Step[] = ["checking", "downloading", "installing"];

export const useUpdate = create<UpdateStore>((set, get) => ({
	supported: null,
	current: null,
	systemInstalls: false,
	step: "idle",
	info: null,
	progress: null,
	error: null,
	onLeaveTable: false,

	start: async () => {
		const { supported } = get();
		if (supported !== null) return supported;
		try {
			const e = await call("update_status", {});
			set({
				supported: e.supported,
				current: e.current,
				systemInstalls: e.systemInstalls,
			});
			return e.supported;
		} catch {
			set({ supported: false });
			return false;
		}
	},

	search: async () => {
		const { step, info } = get();
		if (BUSY_STEPS.includes(step)) return null;
		// Already downloaded: it is not downloaded again until restarting.
		if (step === "ready") return info;
		set({ step: "checking", error: null });
		try {
			const next = await call("update_check", {});
			set({ step: next ? "available" : "up-to-date", info: next });
			return next;
		} catch (e) {
			set({ step: info ? "available" : "idle", error: e });
			return null;
		}
	},

	download: async () => {
		const { step, info } = get();
		if (step !== "available" || !info) return step === "ready";
		set({ step: "downloading", progress: null, error: null });
		const unlisten = await on("update://progress", (p) => {
			if (p.total > 0) set({ progress: Math.min(100, Math.round((p.done / p.total) * 100)) });
		});
		try {
			await call("update_download", { version: info.version });
			set({ step: "ready" });
			return true;
		} catch (e) {
			set({ step: "available", error: e });
			return false;
		} finally {
			unlisten();
			set({ progress: null });
		}
	},

	install: async () => {
		const { step, info } = get();
		if (step !== "ready" || !info) return;
		if (useTable.getState().isActive) {
			set({ onLeaveTable: true });
			return;
		}
		set({ step: "installing", error: null, onLeaveTable: false });
		try {
			await saveNow();
			// If it goes well, the app restarts and this does not return.
			await call("update_install", { version: info.version });
			// Android: the system installer is open; if the person cancels it, it can be pressed again.
			if (get().systemInstalls) set({ step: "ready" });
		} catch (e) {
			// Rust watches for it too: a game the screen did not know about.
			if (waitsForGame(e)) {
				set({ step: "ready", onLeaveTable: true });
				return;
			}
			set({ step: "ready", error: e });
			throw e;
		}
	},
}));

function waitsForGame(e: unknown): boolean {
	const x = e as { code?: string; params?: { reason?: string } } | null;
	return x?.code === "Busy" && x.params?.reason === "game_open";
}
