import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { MissingPack } from "@/bindings/MissingPack";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useDownloadablePacks } from "./downloadable-packs";
import { useOriginalFrames } from "./original-frames";

/**
 * **Marcos que faltan.** Un deck que llega de otro equipo (o una colección)
 * puede pedir marcos que aquí no se han bajado (los «Original», Balatro):
 * sin ellos Rust pinta esas cartas con los de la casa. Este aviso lo dice y
 * los baja con un botón; al terminar, quien lista los packs los vuelve a pedir
 * (`version` de los dos stores) y las cartas se pintan con su marco.
 */
export function MissingPacksNotice({
	deckId,
	className,
}: {
	deckId: string | null | undefined;
	className?: string;
}) {
	const { t, mensaje: message } = useLang();
	const [missing, setMissing] = useState<MissingPack[]>([]);
	const [downloading, setDownloading] = useState(false);
	const originalsVersion = useOriginalFrames((s) => s.version);
	const downloadablesVersion = useDownloadablePacks((s) => s.version);

	useEffect(() => {
		void originalsVersion;
		void downloadablesVersion;
		if (!deckId) {
			setMissing([]);
			return;
		}
		let live = true;
		call("packs_missing", { deckId })
			.then((f) => live && setMissing(f))
			.catch(() => live && setMissing([]));
		return () => {
			live = false;
		};
	}, [deckId, originalsVersion, downloadablesVersion]);

	if (missing.length === 0) return null;

	const download = async () => {
		setDownloading(true);
		try {
			for (const p of missing) {
				if (p.original) await useOriginalFrames.getState().descargar();
				else await useDownloadablePacks.getState().descargar(p.id);
			}
		} catch (e) {
			toast.error(message(e));
		} finally {
			setDownloading(false);
		}
	};

	return (
		<div
			role="status"
			className={cn(
				"flex items-center gap-2.5 rounded-[14px] border border-amber-500/40 bg-amber-500/10 p-2.5 text-xs",
				className,
			)}
		>
			<Icon icon="lucide:triangle-alert" className="size-4 shrink-0 text-amber-500" />
			<span className="min-w-0 flex-1">
				{t("The {packs} frames are missing: these cards are drawn with the house frames.", {
					packs: missing.map((p) => p.nombre).join(", "),
				})}
			</span>
			<Button size="sm" variant="outline" disabled={downloading} onClick={() => void download()}>
				<Icon
					icon={downloading ? "lucide:loader-2" : "lucide:download"}
					className={downloading ? "animate-spin" : undefined}
				/>
				{t("Download")}
			</Button>
		</div>
	);
}
