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
	const filters = () => [{ name: t("Identidad en red"), extensions: ["json"] }];

	const exportDeck = async () => {
		const destination = await saveForExport({ filters: filters() }, "identidad-tapete.json");
		if (!destination) return;
		try {
			await call("net_identity_export", { path: destination });
			toast.success(t("Identidad exportada."));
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
			toast.success(t("Identidad cambiada."));
			setPath(null);
		} catch (e) {
			setPath(null);
			toast.error(
				isAppError(e) && e.code === "Busy"
					? t("Sal de la partida o de la sala antes de cambiar la identidad.")
					: errorMessage(e, t),
			);
		}
	};

	return (
		<>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
				{t("Identidad en red")}
			</h4>
			<p className="text-xs text-muted-foreground">
				{t(
					"Tu identidad es lo que te reconoce en las partidas y los playgroups. Guárdala para jugar con ella desde otro equipo o para recuperarla. Quien tenga el fichero puede jugar como tú: no lo compartas.",
				)}
			</p>
			<div className="flex flex-wrap gap-2.5">
				<Button size="sm" variant="outline" onClick={() => void exportDeck()}>
					{t("Exportar identidad…")}
				</Button>
				<Button size="sm" variant="outline" onClick={() => void choose()}>
					{t("Importar identidad…")}
				</Button>
			</div>
			<ConfirmDialog
				abierto={path !== null}
				onCerrar={() => setPath(null)}
				titulo={t("¿Cambiar la identidad?")}
				descripcion={t(
					"Este equipo pasará a ser el de la identidad del fichero. La de ahora se queda como copia en la carpeta de datos de la app.",
				)}
				accion={t("Cambiar")}
				destructiva
				onConfirmar={() => void importDeck()}
			/>
		</>
	);
}
