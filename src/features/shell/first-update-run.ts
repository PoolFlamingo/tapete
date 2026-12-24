import type { UpdateInfo } from "@/bindings/UpdateInfo";

/** What it needs of `update-store.ts`. */
type UpdateState = {
	step: string;
	start: () => Promise<boolean>;
	search: () => Promise<UpdateInfo | null>;
	download: () => Promise<boolean>;
	install: () => Promise<void>;
};
type UpdateStore = { getState: () => UpdateState; subscribe: (f: () => void) => () => void };

/** How long nothing may happen before the app opens without waiting any more. */
export const LIMITS = {
	/** Asking GitHub for the latest version. */
	checkMs: 10_000,
	/** Without the percentage moving: a slow download that advances is not cut. */
	downloadMs: 30_000,
	/** The installer closes the app: if it is still open after this, it did not. */
	installMs: 60_000,
};

export type FirstUpdateRun = {
	/** `true` if this is already the latest version; `false` if it could not be updated. */
	finished: Promise<boolean>;
	/**
	 * Nobody waits any more: what is downloading goes on, but it is no longer installed by itself
	 * (the app is open, and the usual «Restart» notice comes out).
	 */
	release: () => void;
};

/**
 * Looks for the latest version, downloads it and installs it, with nobody pressing anything. It never
 * rejects and never waits for ever.
 */
export function runFirstUpdate(
	store: UpdateStore,
	noteAttempt: (version: string) => boolean,
): FirstUpdateRun {
	let waiting = true;
	const release = () => {
		waiting = false;
	};

	const update = async (): Promise<boolean> => {
		const { start, search, download, install } = store.getState();
		// A copy that does not come from an installer (development) cannot update.
		if (!(await start())) return true;
		const info = await search();
		if (!info) return store.getState().step === "up-to-date";
		if (!(await download())) return false;
		if (!waiting || !noteAttempt(info.version)) return false;
		await install();
		// It went well: the installer is about to close the app. The clock below decides otherwise.
		return new Promise<boolean>(() => {});
	};

	const finished = new Promise<boolean>((resolve) => {
		let timer: ReturnType<typeof setTimeout> | undefined;
		const finish = (upToDate: boolean) => {
			release();
			clearTimeout(timer);
			unsubscribe();
			resolve(upToDate);
		};
		const wind = () => {
			clearTimeout(timer);
			const { step } = store.getState();
			const ms =
				step === "downloading"
					? LIMITS.downloadMs
					: step === "installing"
						? LIMITS.installMs
						: LIMITS.checkMs;
			timer = setTimeout(() => finish(false), ms);
		};
		const unsubscribe = store.subscribe(wind);
		wind();
		update().then(finish, () => finish(false));
	});
	return { finished, release };
}
