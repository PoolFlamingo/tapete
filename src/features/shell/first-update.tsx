import { type ReactNode, useEffect, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import {
	type FirstUpdate,
	firstUpdate,
	forgetAttempt,
	noteAttempt,
	rememberVersion,
} from "@/lib/first-update";
import { useUpdate } from "@/stores/update-store";
import { type FirstUpdateRun, runFirstUpdate } from "./first-update-run";

/** Decided once, before anything is painted: what is stored changes as soon as the app opens. */
let reason: FirstUpdate | null = null;
/** React mounts twice in development: a single run. */
let run: FirstUpdateRun | null = null;

/**
 * **The app, updated before it opens** (`lib/first-update.ts` says when and why). While it lasts,
 * `App` is not mounted: neither the library nor the autosave touches the data. If there is nothing
 * new, no connection or something fails, the app opens as it is; the exception is data from a newer
 * version, which is not opened without the person saying so.
 */
export function FirstUpdateGate({ children }: { children: ReactNode }) {
	reason ??= firstUpdate();
	const why = reason;
	const [phase, setPhase] = useState<"updating" | "failed" | "open">(
		why === "none" ? "open" : "updating",
	);

	useEffect(() => {
		if (phase !== "updating") return;
		let alive = true;
		run ??= runFirstUpdate(useUpdate, noteAttempt);
		void run.finished.then((upToDate) => {
			if (alive) setPhase(why === "older" && !upToDate ? "failed" : "open");
		});
		return () => {
			alive = false;
		};
	}, [phase, why]);

	useEffect(() => {
		if (phase === "open") rememberVersion();
	}, [phase]);

	if (phase === "open") return children;
	return (
		<FirstUpdateScreen
			failed={phase === "failed"}
			canSkip={why === "fresh"}
			onOpen={() => {
				run?.release();
				setPhase("open");
			}}
			onRetry={() => {
				run = null;
				forgetAttempt();
				setPhase("updating");
			}}
		/>
	);
}

function FirstUpdateScreen({
	failed,
	canSkip,
	onOpen,
	onRetry,
}: {
	failed: boolean;
	canSkip: boolean;
	onOpen: () => void;
	onRetry: () => void;
}) {
	const { t } = useLang();
	const step = useUpdate((s) => s.step);
	const progress = useUpdate((s) => s.progress);
	const installing = step === "installing";
	return (
		<main className="flex h-svh flex-col items-center justify-center gap-5 bg-background p-6 text-center text-foreground">
			<Logo className="size-16" />
			{failed ? (
				<>
					<div className="flex max-w-sm flex-col gap-1.5">
						<h1 className="text-base font-semibold">{t("Tapete needs to update")}</h1>
						<p className="text-xs text-balance text-muted-foreground">
							{t(
								"Your decks were saved with a newer version and this one could damage them. Check your connection and try again.",
							)}
						</p>
					</div>
					<div className="flex flex-wrap justify-center gap-2.5">
						<Button size="sm" onClick={onRetry}>
							<Icon icon="lucide:refresh-cw" className="size-4" />
							{t("Try again")}
						</Button>
						<Button size="sm" variant="outline" onClick={onOpen}>
							{t("Open anyway")}
						</Button>
					</div>
				</>
			) : (
				<>
					<div className="flex max-w-sm flex-col gap-1.5" role="status">
						<h1 className="text-base font-semibold">{t("Getting the latest version ready…")}</h1>
						<p className="text-xs text-balance text-muted-foreground">
							{installing
								? t("Tapete will close and open again by itself.")
								: t("It only takes a moment.")}
						</p>
					</div>
					<Progress
						value={installing ? 100 : (progress ?? 0)}
						className="h-1.5 w-56"
						aria-label={t("Getting the latest version ready…")}
					/>
					{canSkip && (
						<Button
							size="sm"
							variant="ghost"
							onClick={onOpen}
							disabled={installing}
							className="text-muted-foreground"
						>
							{t("Open without updating")}
						</Button>
					)}
				</>
			)}
		</main>
	);
}
