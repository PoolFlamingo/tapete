import { getVersion } from "@tauri-apps/api/app";
import { Fragment, type ReactNode, useEffect, useState } from "react";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { LanguagePicker } from "@/components/language-picker";
import { useLang } from "@/components/language-provider";
import { SectionBar, type SectionEntry, SectionList } from "@/components/section-list";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useFormFactor } from "@/lib/form-factor";
import { backOnEscape } from "@/lib/mobile-section";
import { Appearance } from "./appearance";
import { FramePackSettings } from "./frame-packs";
import { LanguageNames } from "./language-names";
import { StorageSettings } from "./storage";
import { TableSettings } from "./table";
import { RestartToUpdate, Updates } from "./updates";

/** Ajustes de la app: idioma, actualizaciones, nombres en otros idiomas y apariencia. */
export function SettingsDialog({
	open,
	onOpenChange,
}: {
	open: boolean;
	onOpenChange: (isOpen: boolean) => void;
}) {
	const { t, lang, setLang } = useLang();
	const version = useVersion();
	const mobile = useFormFactor().tamano === "movil";
	// En móvil, una lista que entra en cada sección (`null` = la lista).
	const [section, setSection] = useState<string | null>(null);
	useEffect(() => {
		if (!open) setSection(null);
	}, [open]);

	const sections: (SectionEntry & { cuerpo: ReactNode })[] = [
		{
			id: "idioma",
			titulo: t("Idioma"),
			icono: "lucide:languages",
			cuerpo: (
				<div className="flex items-center justify-between gap-2.5 rounded-lg border p-2.5">
					<span className="flex items-center gap-2 text-xs font-medium">
						<Icon icon="lucide:languages" className="size-3.5" />
						{t("Idioma")}
					</span>
					<LanguagePicker valor={lang} onCambio={setLang} ariaLabel={t("Idioma")} />
				</div>
			),
		},
		{
			id: "actualizaciones",
			titulo: t("Actualizaciones"),
			icono: "lucide:refresh-cw",
			cuerpo: <Updates />,
		},
		{
			id: "nombres",
			titulo: t("Nombres en otros idiomas"),
			icono: "lucide:globe",
			cuerpo: <LanguageNames />,
		},
		{
			id: "aspecto",
			titulo: t("Apariencia"),
			icono: "lucide:palette",
			cuerpo: <Appearance />,
		},
		{
			id: "mesa",
			titulo: t("Mesa de juego"),
			icono: "lucide:swords",
			cuerpo: <TableSettings fija={mobile} />,
		},
		{
			id: "marcos",
			titulo: t("Packs de marcos"),
			icono: "lucide:frame",
			cuerpo: <FramePackSettings />,
		},
		{
			id: "almacenamiento",
			titulo: t("Almacenamiento"),
			icono: "lucide:hard-drive",
			cuerpo: <StorageSettings />,
		},
	];
	const isOpen = mobile ? sections.find((s) => s.id === section) : undefined;

	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			<AdaptiveDialog
				className="sm:max-w-3xl"
				cambiosSinGuardar={false}
				onEscapeKeyDown={backOnEscape(isOpen !== undefined, () => setSection(null))}
			>
				<DialogHeader>
					<DialogTitle>{t("Ajustes")}</DialogTitle>
					<DialogDescription className="flex flex-wrap items-center justify-between gap-2.5">
						<span className="flex flex-col gap-0.5">
							<span>{t("Idioma, aspecto, mesa de juego, actualizaciones y almacenamiento.")}</span>
							{/* La licencia del logo (CC BY 3.0) pide atribución visible. */}
							<span className="text-[11px]">
								{t("Logo e iconos de juego: game-icons.net (CC BY 3.0)")}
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
				<DialogCuerpo>
					{!mobile ? (
						<div className="flex flex-col gap-4">
							{sections.map((s) => (
								<Fragment key={s.id}>{s.cuerpo}</Fragment>
							))}
						</div>
					) : isOpen ? (
						<div className="flex flex-col gap-2.5">
							<SectionBar titulo={isOpen.titulo} onVolver={() => setSection(null)} />
							{isOpen.cuerpo}
						</div>
					) : (
						<SectionList secciones={sections} onElegir={setSection} />
					)}
				</DialogCuerpo>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** La versión de la app (la de `tauri.conf.json`), leída a Tauri una vez. */
function useVersion(): string | null {
	const [version, setVersion] = useState<string | null>(null);
	useEffect(() => {
		getVersion()
			.then((v) => setVersion(`v${v}`))
			.catch(() => setVersion(null));
	}, []);
	return version;
}
