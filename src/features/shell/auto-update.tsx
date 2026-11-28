import { useEffect, useRef } from "react";
import { toast } from "sonner";
import type { UpdateInfo } from "@/bindings/UpdateInfo";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { useUpdate } from "@/stores/update-store";

/** The first check waits until the app has fully started. */
const FIRST_CHECK_MS = 8_000;
const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;

/**
 * If it is on in Settings (it is by default): checks for a new version at startup and every 6 hours
 * and downloads it without bothering (the notices, in `useUpdateNotices`). Without network or
 * without a release it says nothing.
 */
export function useAutoUpdate() {
	const lang = useLang();
	const texts = useRef(lang);
	texts.current = lang;
	const active = useUi((s) => s.autoUpdate);

	useEffect(() => {
		if (!active) return;
		let alive = true;
		const checkUpdates = async () => {
			const a = useUpdate.getState();
			if (!(await a.start()) || !alive) return;
			const info = await a.search();
			if (!info || !alive) return;
			// The notices are put up by `useUpdateNotices`.
			await useUpdate.getState().download();
		};
		const firstId = setTimeout(checkUpdates, FIRST_CHECK_MS);
		const timer = setInterval(checkUpdates, CHECK_EVERY_MS);
		return () => {
			alive = false;
			clearTimeout(firstId);
			clearInterval(timer);
		};
	}, [active]);
}

/**
 * The update notices, whether it downloads on its own or from Settings: one while downloading (with
 * the percentage) that turns into “ready, restart” when done, and another if the download fails.
 * Mounted once in `App`.
 */
export function useUpdateNotices() {
	const lang = useLang();
	const texts = useRef(lang);
	texts.current = lang;
	useEffect(() => {
		let notified: string | null = null;
		return useUpdate.subscribe((s, before) => {
			const { t, message } = texts.current;
			const info = s.info;
			if (!info) return;
			if (
				s.step === "downloading" &&
				(before.step !== "downloading" || s.progress !== before.progress)
			) {
				toast.loading(t("Downloading Tapete {version}…", { version: info.version }), {
					id: NOTICE_ID,
					description: s.progress !== null ? `${s.progress} %` : undefined,
				});
			} else if (s.step === "ready" && before.step === "downloading" && notified !== info.version) {
				notified = info.version;
				notify(info, s.systemInstalls, texts.current);
			} else if (s.step === "available" && before.step === "downloading") {
				toast.error(t("The update couldn't be downloaded."), {
					id: NOTICE_ID,
					description: s.error ? message(s.error) : undefined,
					action: {
						label: t("Download from GitHub"),
						onClick: () => void call("update_open_release", {}),
					},
				});
			}
			if (s.onLeaveTable && !before.onLeaveTable) {
				toast.info(t("It will be installed when you leave the table."), { id: NOTICE_ID });
			}
		});
	}, []);
	// Installation requested with the table open: it is done on leaving it.
	useEffect(
		() =>
			useTable.subscribe((s, before) => {
				const a = useUpdate.getState();
				if (before.isActive && !s.isActive && a.onLeaveTable) {
					a.install().catch((e) => toast.error(texts.current.message(e)));
				}
			}),
		[],
	);
}

const NOTICE_ID = "update";

function notify(
	info: UpdateInfo,
	systemInstalls: boolean,
	{ t, message }: ReturnType<typeof useLang>,
) {
	toast.success(t("Tapete {version} is ready", { version: info.version }), {
		id: NOTICE_ID,
		duration: Number.POSITIVE_INFINITY,
		description: systemInstalls
			? t("Android will ask you to confirm the installation.")
			: info.needsPermission
				? t("It installs when you restart; your system will ask for your password.")
				: t("It installs when you restart the app."),
		action: {
			label: systemInstalls ? t("Install") : t("Restart"),
			onClick: () => {
				useUpdate
					.getState()
					.install()
					.catch((e) => toast.error(message(e)));
			},
		},
	});
}

/** In the top bar, while there is a downloaded version not yet installed. */
export function UpdateButton() {
	const { t, message } = useLang();
	const step = useUpdate((s) => s.step);
	const info = useUpdate((s) => s.info);
	const waiting = useUpdate((s) => s.onLeaveTable);
	const bySystem = useUpdate((s) => s.systemInstalls);
	if ((step !== "ready" && step !== "installing") || !info) return null;
	const install = () => {
		toast.dismiss(NOTICE_ID);
		useUpdate
			.getState()
			.install()
			.catch((e) => toast.error(message(e)));
	};
	return (
		<WithTooltip
			content={
				waiting
					? t("It will be installed when you leave the table.")
					: bySystem
						? t("Opens the Android installer with the new version.")
						: info.needsPermission
							? t("Restarts the app with the new version. Your system will ask for your password.")
							: t("Restarts the app with the new version.")
			}
		>
			<Button
				size="sm"
				variant="outline"
				onClick={install}
				disabled={step === "installing" || waiting}
			>
				{step === "installing" ? (
					<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
				) : (
					<Icon icon="lucide:arrow-up-circle" className="size-4 text-primary" />
				)}
				{t("Update to {version}", { version: info.version })}
			</Button>
		</WithTooltip>
	);
}

/**
 * The little dot on the Settings button: amber and pulsing while a new version downloads; the app
 * color when it is ready to install.
 */
export function UpdateDot() {
	const step = useUpdate((s) => s.step);
	if (step !== "downloading" && step !== "ready" && step !== "installing") return null;
	return (
		<span
			aria-hidden
			className={cn(
				"absolute top-1 right-1 size-2 rounded-full ring-2 ring-background",
				step === "downloading" ? "animate-pulse bg-amber-500" : "bg-primary",
			)}
		/>
	);
}

/** What the Settings button says while an update is in progress. */
export function useSettingsNotice(): string | null {
	const { t } = useLang();
	const step = useUpdate((s) => s.step);
	const info = useUpdate((s) => s.info);
	const bySystem = useUpdate((s) => s.systemInstalls);
	if (!info) return null;
	if (step === "downloading") return t("Downloading {version}…", { version: info.version });
	if (step === "ready" || step === "installing")
		return bySystem
			? t("{version} is ready: install it from Settings.", { version: info.version })
			: t("{version} is ready: restart from Settings.", { version: info.version });
	return null;
}
