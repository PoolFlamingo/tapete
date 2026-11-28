import { useState } from "react";
import { toast } from "sonner";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { openForImport, saveForExport } from "@/lib/dialogs";
import { errorMessage, isAppError } from "@/lib/errors";
import { call } from "@/lib/ipc";

/**
 * **Ajustes > Mesa > Identidad en red**: exportar la identidad de la
 * instalación a un fichero (para jugar con ella desde otro equipo o para
 * tener copia) e importar la de otro. Todo lo hace Rust (`red_identidad_*`).
 * Importar pregunta antes y no deja con una partida o una sala abiertas.
 */
export function NetIdentity() {
	const { t } = useLang();
	const [path, setPath] = useState<string | null>(null);
	const filters = () => [{ name: t("Online identity"), extensions: ["json"] }];

	const exportDeck = async () => {
		const destination = await saveForExport({ filters: filters() }, "identidad-tapete.json");
		if (!destination) return;
		try {
			await call("net_identity_export", { path: destination });
			toast.success(t("Identity exported."));
		} catch (e) {
			toast.error(errorMessage(e, t));
		}
	};

	const choose = async () => {
		const r = await openForImport({ multiple: false, filters: filters() });
		if (r?.[0]) setPath(r[0]);
	};

	const importDeck = async () => {
		if (!path) return;
		try {
			await call("net_identity_import", { path: path });
			toast.success(t("Identity changed."));
			setPath(null);
		} catch (e) {
			setPath(null);
			toast.error(
				isAppError(e) && e.code === "Busy"
					? t("Leave the game or the room before changing the identity.")
					: errorMessage(e, t),
			);
		}
	};

	return (
		<>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
				{t("Online identity")}
			</h4>
			<p className="text-xs text-muted-foreground">
				{t(
					"Your identity is what recognises you in games and playgroups. Save it to play with it from another computer or to recover it. Anyone who has the file can play as you: don't share it.",
				)}
			</p>
			<div className="flex flex-wrap gap-2.5">
				<Button size="sm" variant="outline" onClick={() => void exportDeck()}>
					{t("Export identity…")}
				</Button>
				<Button size="sm" variant="outline" onClick={() => void choose()}>
					{t("Import identity…")}
				</Button>
			</div>
			<ConfirmDialog
				abierto={path !== null}
				onCerrar={() => setPath(null)}
				titulo={t("Change the identity?")}
				descripcion={t(
					"This computer will take on the identity in the file. The current one is kept as a backup in the app's data folder.",
				)}
				accion={t("Change")}
				destructiva
				onConfirmar={() => void importDeck()}
			/>
		</>
	);
}
