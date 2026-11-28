import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { LanguageNamesInfo } from "@/bindings/LanguageNamesInfo";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { call, on } from "@/lib/ipc";

/**
 * **Nombres en otros idiomas** (descarga opcional): el índice de MTGJSON con
 * el nombre impreso de cada carta en cada idioma, para encontrar sin red las
 * cartas escritas en español (u otro idioma) que Scryfall no tiene impresas
 * así. Sin él se pregunta en línea a magicthegathering.io, que es lento.
 */
export function LanguageNames() {
	const { t, mensaje: message } = useLang();
	const [info, setInfo] = useState<LanguageNamesInfo | null>(null);
	const [progress, setProgress] = useState<number | null>(null);
	const [reading, setReading] = useState(false);

	const load = () =>
		call("names_index_info", {})
			.then(setInfo)
			.catch(() => setInfo(null));
	useEffect(() => {
		void load();
	}, []);

	const download = async () => {
		setProgress(0);
		setReading(false);
		const unlisten = await on("names://progress", (p) => {
			if (p.fase === "leyendo") setReading(true);
			else if (p.total > 0) setProgress(Math.round((p.hecho / p.total) * 100));
		});
		try {
			setInfo(await call("names_index_download", {}));
		} catch (e) {
			toast.error(message(e));
		} finally {
			unlisten();
			setProgress(null);
			setReading(false);
		}
	};

	const [confirmRemove, setConfirmRemove] = useState(false);
	const remove = async () => {
		try {
			await call("names_index_remove", {});
		} catch (e) {
			toast.error(message(e));
		}
		await load();
	};

	const mb = Math.round((info?.tamano ?? 0) / (1024 * 1024));
	return (
		<div className="flex flex-col gap-2 rounded-lg border p-2.5">
			<div className="flex items-center justify-between gap-2.5">
				<span className="flex items-center gap-2 text-xs font-medium">
					<Icon icon="lucide:globe" className="size-3.5" />
					{t("Nombres en otros idiomas")}
				</span>
				<div className="flex items-center gap-1.5">
					{info?.descargado && progress === null && (
						<Button size="xs" variant="ghost" onClick={() => setConfirmRemove(true)}>
							<Icon icon="lucide:trash-2" />
							{t("Quitar")}
						</Button>
					)}
					<Button size="xs" variant="outline" onClick={download} disabled={progress !== null}>
						{progress !== null ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:download" />
						)}
						{info?.descargado ? t("Actualizar") : t("Descargar (unos {mb} MB)", { mb })}
					</Button>
				</div>
			</div>
			<p className="text-xs text-muted-foreground">
				{t(
					"Para encontrar las cartas escritas por su nombre en español u otro idioma que Scryfall no tiene impresas así (las antiguas, sobre todo), en la lista y al vincular. Sin descargarlo se pregunta en línea, más despacio.",
				)}
			</p>
			{progress !== null && (
				<div className="flex items-center gap-2 text-[11px] text-muted-foreground">
					<Progress value={reading ? 100 : progress} className="h-1.5 flex-1" />
					<span>{reading ? t("Preparando el índice…") : `${progress} %`}</span>
				</div>
			)}
			{info?.descargado && progress === null && (
				<p className="text-[11px] text-muted-foreground">
					{t("{n} nombres descargados.", { n: info.nombres })}
				</p>
			)}
			<ConfirmDialog
				abierto={confirmRemove}
				onCerrar={() => setConfirmRemove(false)}
				titulo={t("¿Quitar los nombres en otros idiomas?")}
				descripcion={t("Para volver a tenerlos hay que descargarlos otra vez ({mb} MB).", { mb })}
				accion={t("Quitar")}
				destructiva
				onConfirmar={() => void remove()}
			/>
		</div>
	);
}
