import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { ModoPaquete } from "@/bindings/ModoPaquete";
import type { PackageInfo } from "@/bindings/PackageInfo";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { safeName } from "@/features/export/actions";
import { useLibrary } from "@/features/library/store";
import { saveForExport } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { useIsMobile } from "@/lib/platform";
import { errorText, formatBytes } from "./logic";
import { ModePicker } from "./parts";
import { useTransferUi } from "./store";

/**
 * **Compartir un deck**: el `.pbdeck` optimizado, en calidad original o sin proxies. En el móvil se
 * ofrece a otra app («Compartir…»: Archivos, un mensaje…); en el ordenador se
 * guarda («Guardar como…»). Con varios decks elegidos solo se puede enviar a
 * otro equipo.
 */
export function ShareDialog() {
	const d = useTransferUi((s) => (s.dialogo?.tipo === "compartir" ? s.dialogo : null));
	const close = useTransferUi((s) => s.cerrar);
	return (
		<Dialog open={d !== null} onOpenChange={(o) => !o && close()}>
			{d && <Content key={d.ids.join(",")} ids={d.ids} onCerrar={close} />}
		</Dialog>
	);
}

function Content({ ids, onCerrar: onClose }: { ids: string[]; onCerrar: () => void }) {
	const { t, mensaje: message, lang } = useLang();
	const mobile = useIsMobile();
	const decks = useLibrary((s) => s.decks) ?? [];
	const only = ids.length === 1 ? (decks.find((d) => d.id === ids[0]) ?? null) : null;
	const [info, setInfo] = useState<PackageInfo | null>(null);
	const [mode, setMode] = useState<ModoPaquete>("optimizado");
	const [busy, setBusy] = useState(false);

	useEffect(() => {
		if (!only) return;
		let alive = true;
		call("deck_package_info", { id: only.id })
			.then((i) => alive && setInfo(i))
			.catch(() => {});
		return () => {
			alive = false;
		};
	}, [only]);

	// Un deck sin proxies no tiene nada que elegir ni que comprimir.
	const chosen: ModoPaquete = info?.proxies ? mode : "original";

	const save = async () => {
		if (!only) return;
		setBusy(true);
		try {
			const destination = await saveForExport(
				{
					title: t("Guardar el deck"),
					filters: [{ name: "Tapete", extensions: ["pbdeck"] }],
				},
				safeName(only.name, "pbdeck"),
			);
			if (!destination) return;
			const bytes = await call("deck_package_save", {
				id: only.id,
				path: destination,
				mode: chosen,
			});
			toast.success(t("Deck guardado ({mb})", { mb: formatBytes(bytes, lang) }), {
				action: {
					label: t("Mostrar en carpeta"),
					onClick: () => void call("export_reveal", { path: destination }),
				},
			});
			onClose();
		} catch (e) {
			toast.error(errorText(e, t, message));
		} finally {
			setBusy(false);
		}
	};

	const share = async () => {
		if (!only) return;
		setBusy(true);
		try {
			await call("deck_package_share", { id: only.id, mode: chosen });
			onClose();
		} catch (e) {
			toast.error(errorText(e, t, message));
		} finally {
			setBusy(false);
		}
	};

	const send = () => {
		onClose();
		useTransferUi.getState().abrirPasar({ pestana: "enviar", ids });
	};

	return (
		<AdaptiveDialog className="text-xs sm:max-w-md" cambiosSinGuardar={false}>
			<DialogHeader>
				<DialogTitle>{t("Compartir")}</DialogTitle>
				<DialogDescription className="text-xs">
					{only ? only.name : t("{n} decks elegidos", { n: ids.length })}
				</DialogDescription>
			</DialogHeader>
			<DialogCuerpo>
				<div className="flex flex-col gap-3 p-1">
					{only && info?.proxies && (
						<div className="flex flex-col gap-1.5">
							<ModePicker
								modo={mode}
								onCambio={setMode}
								info={info}
								sinProxies={t(
									"Solo van las cartas originales: quien lo abra baja las imágenes de las vinculadas.",
								)}
							/>
						</div>
					)}
					{only && (
						<p className="text-muted-foreground">
							{mobile
								? t("Se guarda en un fichero .pbdeck y eliges con qué app compartirlo.")
								: t("Se guarda en un fichero .pbdeck que puedes mandar o abrir en otro equipo.")}
						</p>
					)}
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose}>
					{t("Cerrar")}
				</Button>
				<Button size="sm" variant="outline" onClick={send}>
					<Icon icon="lucide:arrow-left-right" />
					{t("Enviar a otro equipo…")}
				</Button>
				{only &&
					(mobile ? (
						<Button size="sm" onClick={() => void share()} disabled={busy}>
							<Icon
								icon={busy ? "lucide:loader-2" : "lucide:share-2"}
								className={busy ? "animate-spin" : undefined}
							/>
							{t("Compartir…")}
						</Button>
					) : (
						<Button size="sm" onClick={() => void save()} disabled={busy}>
							<Icon
								icon={busy ? "lucide:loader-2" : "lucide:save"}
								className={busy ? "animate-spin" : undefined}
							/>
							{t("Guardar como…")}
						</Button>
					))}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
