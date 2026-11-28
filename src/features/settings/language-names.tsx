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
 * **Names in other languages** (optional download): the MTGJSON index with the printed name of each
 * card in each language, to find offline the cards written in Spanish (or another language) that
 * Scryfall does not have printed that way. Without it, magicthegathering.io is queried online,
 * which is slow.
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
					{t("Names in other languages")}
				</span>
				<div className="flex items-center gap-1.5">
					{info?.descargado && progress === null && (
						<Button size="xs" variant="ghost" onClick={() => setConfirmRemove(true)}>
							<Icon icon="lucide:trash-2" />
							{t("Remove")}
						</Button>
					)}
					<Button size="xs" variant="outline" onClick={download} disabled={progress !== null}>
						{progress !== null ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:download" />
						)}
						{info?.descargado ? t("Update") : t("Download (about {mb} MB)", { mb })}
					</Button>
				</div>
			</div>
			<p className="text-xs text-muted-foreground">
				{t(
					"To find cards written by their Spanish (or other language) name that Scryfall doesn't have printed that way (mostly old ones), in the list and when linking. Without it, an online service is asked, more slowly.",
				)}
			</p>
			{progress !== null && (
				<div className="flex items-center gap-2 text-[11px] text-muted-foreground">
					<Progress value={reading ? 100 : progress} className="h-1.5 flex-1" />
					<span>{reading ? t("Preparing the index…") : `${progress} %`}</span>
				</div>
			)}
			{info?.descargado && progress === null && (
				<p className="text-[11px] text-muted-foreground">
					{t("{n} names downloaded.", { n: info.nombres })}
				</p>
			)}
			<ConfirmDialog
				abierto={confirmRemove}
				onCerrar={() => setConfirmRemove(false)}
				titulo={t("Remove the names in other languages?")}
				descripcion={t("To get them back you'll have to download them again ({mb} MB).", { mb })}
				accion={t("Remove")}
				destructiva
				onConfirmar={() => void remove()}
			/>
		</div>
	);
}
