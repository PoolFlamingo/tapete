import { getVersion } from "@tauri-apps/api/app";
import { Fragment, type ReactNode, useEffect, useState } from "react";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { LanguagePicker } from "@/components/language-picker";
import { useLang } from "@/components/language-provider";
import { SectionBar, type SectionEntry, SectionList } from "@/components/section-list";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useFormFactor } from "@/lib/form-factor";
import { backOnEscape } from "@/lib/mobile-section";
import { useIsMobile } from "@/lib/platform";
import { AboutSettings } from "./about";
import { Appearance } from "./appearance";
import { FramePackSettings } from "./frame-packs";
import { LanguageNames } from "./language-names";
import { StorageSettings } from "./storage";
import { TableSettings } from "./table";
import { TraySettings } from "./tray";
import { RestartToUpdate, Updates } from "./updates";

/** App settings: language, updates, names in other languages and appearance. */
export function SettingsDialog({
	open,
	onOpenChange,
}: {
	open: boolean;
	onOpenChange: (isOpen: boolean) => void;
}) {
	const { t, lang, setLang } = useLang();
	const version = useVersion();
	const mobile = useFormFactor().size === "phone";
	const noTray = useIsMobile();
	// On mobile, a list that goes into each section (`null` = the list).
	const [section, setSection] = useState<string | null>(null);
	useEffect(() => {
		if (!open) setSection(null);
	}, [open]);

	const sections: (SectionEntry & { body: ReactNode })[] = [
		{
			id: "language",
			title: t("Language"),
			icon: "lucide:languages",
			body: (
				<div className="flex items-center justify-between gap-2.5 rounded-lg border p-2.5">
					<span className="flex items-center gap-2 text-xs font-medium">
						<Icon icon="lucide:languages" className="size-3.5" />
						{t("Language")}
					</span>
					<LanguagePicker value={lang} onChange={setLang} ariaLabel={t("Language")} />
				</div>
			),
		},
		{
			id: "updates",
			title: t("Updates"),
			icon: "lucide:refresh-cw",
			body: <Updates />,
		},
		...(noTray
			? []
			: [
					{
						id: "tray",
						title: t("System tray"),
						icon: "lucide:panel-bottom",
						body: <TraySettings />,
					},
				]),
		{
			id: "names",
			title: t("Names in other languages"),
			icon: "lucide:globe",
			body: <LanguageNames />,
		},
		{
			id: "appearance",
			title: t("Appearance"),
			icon: "lucide:palette",
			body: <Appearance />,
		},
		{
			id: "table",
			title: t("Game table"),
			icon: "lucide:swords",
			body: <TableSettings fixed={mobile} />,
		},
		{
			id: "frames",
			title: t("Frame packs"),
			icon: "lucide:frame",
			body: <FramePackSettings />,
		},
		{
			id: "storage",
			title: t("Storage"),
			icon: "lucide:hard-drive",
			body: <StorageSettings />,
		},
		{
			id: "about",
			title: t("About"),
			icon: "lucide:info",
			body: <AboutSettings />,
		},
	];
	const isOpen = mobile ? sections.find((s) => s.id === section) : undefined;

	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			<AdaptiveDialog
				className="sm:max-w-3xl"
				unsavedChanges={false}
				onEscapeKeyDown={backOnEscape(isOpen !== undefined, () => setSection(null))}
			>
				<DialogHeader>
					<DialogTitle>{t("Settings")}</DialogTitle>
					<DialogDescription className="flex flex-wrap items-center justify-between gap-2.5">
						<span className="flex flex-col gap-0.5">
							<span>{t("Language, appearance, game table, updates and storage.")}</span>
							{/* The logo license (CC BY 3.0) requires visible attribution. */}
							<span className="text-[11px]">
								{t("Logo and game icons: game-icons.net (CC BY 3.0)")}
							</span>
						</span>
						<span className="flex items-center gap-2">
							<RestartToUpdate />
							{version && (
								<span className="rounded-md border px-2 py-0.5 font-mono text-[11px] text-muted-foreground">
									Tapete {version}
								</span>
							)}
						</span>
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					{!mobile ? (
						<div className="flex flex-col gap-4">
							{sections.map((s) => (
								<Fragment key={s.id}>{s.body}</Fragment>
							))}
						</div>
					) : isOpen ? (
						<div className="flex flex-col gap-2.5">
							<SectionBar title={isOpen.title} onBack={() => setSection(null)} />
							{isOpen.body}
						</div>
					) : (
						<SectionList sections={sections} onPick={setSection} />
					)}
				</DialogBody>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** The app version (the one in `tauri.conf.json`), read from Tauri once. */
function useVersion(): string | null {
	const [version, setVersion] = useState<string | null>(null);
	useEffect(() => {
		getVersion()
			.then((v) => setVersion(`v${v}`))
			.catch(() => setVersion(null));
	}, []);
	return version;
}
