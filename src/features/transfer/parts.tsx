import type { ModoPaquete } from "@/bindings/ModoPaquete";
import type { OpStatus } from "@/bindings/OpStatus";
import type { PackageInfo } from "@/bindings/PackageInfo";
import type { ResultadoPasar } from "@/bindings/ResultadoPasar";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { cn } from "@/lib/utils";
import type { ImageDownloadProgress } from "./images";
import { errorText, formatBytes, packageSize } from "./logic";

/**
 * How a package goes: optimized, in original quality or without proxies. With `info` it shows what
 * each option weighs. `sinProxies`: what happens to whoever receives it.
 */
export function ModePicker({
	modo: mode,
	onCambio: onUpdate,
	info,
	sinProxies: withoutProxies,
}: {
	modo: ModoPaquete;
	onCambio: (m: ModoPaquete) => void;
	info?: PackageInfo;
	sinProxies: string;
}) {
	const { t, lang } = useLang();
	const sizeLabel = (m: ModoPaquete) => formatBytes(packageSize(info, m), lang);
	return (
		<>
			<ToggleGroup
				type="single"
				variant="outline"
				size="sm"
				value={mode}
				onValueChange={(v) => v && onUpdate(v as ModoPaquete)}
				className="w-full flex-wrap"
			>
				<ToggleGroupItem value="optimizado" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info
						? t("Optimized ({peso})", { peso: `≈ ${sizeLabel("optimizado")}` })
						: t("Optimized")}
				</ToggleGroupItem>
				<ToggleGroupItem value="original" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info
						? t("Original quality ({peso})", { peso: sizeLabel("original") })
						: t("Original quality")}
				</ToggleGroupItem>
				<ToggleGroupItem value="sinProxies" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info
						? t("Without proxies ({peso})", { peso: sizeLabel("sinProxies") })
						: t("Without proxies")}
				</ToggleGroupItem>
			</ToggleGroup>
			<p className="text-[11px] leading-snug text-muted-foreground">
				{mode === "optimizado"
					? t(
							"Your own images and designs are sent compressed so they weigh far less. It doesn't show in print and your originals don't change.",
						)
					: mode === "original"
						? t("Your own images and designs are sent as they are, uncompressed.")
						: withoutProxies}
			</p>
		</>
	);
}

const ICONS: Record<OpStatus, { icono: string; clase: string }> = {
	hecho: { icono: "lucide:check", clase: "text-emerald-500" },
	rechazado: { icono: "lucide:minus", clase: "text-muted-foreground" },
	fallo: { icono: "lucide:x", clase: "text-destructive" },
};

/** What happened to each deck. `onAbrir` (only when receiving): the “Open” button. */
export function Results({
	resultados: results,
	onAbrir: onOpen,
}: {
	resultados: ResultadoPasar[];
	onAbrir?: (r: ResultadoPasar) => void;
}) {
	const { t, mensaje: message } = useLang();
	if (results.length === 0) return null;
	return (
		<ul className="flex flex-col gap-1 p-1">
			{results.map((r, i) => {
				const ic = ICONS[r.estado];
				const detail =
					r.estado === "rechazado"
						? t("Not received")
						: r.estado === "fallo"
							? errorText(r.error, t, message)
							: r.reemplazado
								? t("Replaced")
								: t("Saved");
				return (
					<li key={i} className="flex items-center gap-2 rounded-lg border px-2 py-1.5">
						<Icon icon={ic.icono} className={cn("size-4 shrink-0", ic.clase)} />
						<div className="min-w-0 flex-1">
							<div className="truncate font-medium">{r.nombre}</div>
							<div className="text-muted-foreground">{detail}</div>
						</div>
						{onOpen && r.estado === "hecho" && r.deckId && (
							<Button size="xs" variant="outline" onClick={() => onOpen(r)}>
								{t("Open")}
							</Button>
						)}
					</li>
				);
			})}
		</ul>
	);
}

/** “Downloading the images…” after receiving “original cards only”. */
export function ImagesProgressBar({
	avance: progressValue,
	fallidas: failedCount,
}: {
	avance: ImageDownloadProgress | null;
	fallidas: number;
}) {
	const { t } = useLang();
	if (!progressValue && failedCount === 0) return null;
	return (
		<div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
			{progressValue ? (
				<>
					<div className="flex items-center justify-between">
						<span>{t("Downloading the card images…")}</span>
						<span className="tabular-nums text-muted-foreground">
							{progressValue.hechas}/{progressValue.total}
						</span>
					</div>
					<Progress
						value={progressValue.total > 0 ? (progressValue.hechas / progressValue.total) * 100 : 0}
					/>
				</>
			) : (
				<span>{t("Images downloaded.")}</span>
			)}
			{failedCount > 0 && (
				<span className="text-amber-500">
					{t("{n} images couldn't be downloaded: they stay blank until you look them up.", {
						n: failedCount,
					})}
				</span>
			)}
		</div>
	);
}
