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
 * Cómo va un paquete: optimizado, en calidad original o sin proxies. Con `info`
 * enseña lo que pesa cada opción. `sinProxies`: lo que le pasa a quien lo reciba.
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
						? t("Optimizado ({peso})", { peso: `≈ ${sizeLabel("optimizado")}` })
						: t("Optimizado")}
				</ToggleGroupItem>
				<ToggleGroupItem value="original" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info
						? t("Calidad original ({peso})", { peso: sizeLabel("original") })
						: t("Calidad original")}
				</ToggleGroupItem>
				<ToggleGroupItem value="sinProxies" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info ? t("Sin proxies ({peso})", { peso: sizeLabel("sinProxies") }) : t("Sin proxies")}
				</ToggleGroupItem>
			</ToggleGroup>
			<p className="text-[11px] leading-snug text-muted-foreground">
				{mode === "optimizado"
					? t(
							"Van tus imágenes propias y tus diseños, comprimidos para que pesen mucho menos. Al imprimir no se nota y tus originales no cambian.",
						)
					: mode === "original"
						? t("Van tus imágenes propias y tus diseños tal como están, sin comprimir.")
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

/** Qué pasó con cada deck. `onAbrir` (solo al recibir): el botón «Abrir». */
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
						? t("No recibido")
						: r.estado === "fallo"
							? errorText(r.error, t, message)
							: r.reemplazado
								? t("Reemplazado")
								: t("Guardado");
				return (
					<li key={i} className="flex items-center gap-2 rounded-lg border px-2 py-1.5">
						<Icon icon={ic.icono} className={cn("size-4 shrink-0", ic.clase)} />
						<div className="min-w-0 flex-1">
							<div className="truncate font-medium">{r.nombre}</div>
							<div className="text-muted-foreground">{detail}</div>
						</div>
						{onOpen && r.estado === "hecho" && r.deckId && (
							<Button size="xs" variant="outline" onClick={() => onOpen(r)}>
								{t("Abrir")}
							</Button>
						)}
					</li>
				);
			})}
		</ul>
	);
}

/** «Bajando las imágenes…» tras recibir «solo cartas originales». */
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
						<span>{t("Bajando las imágenes de las cartas…")}</span>
						<span className="tabular-nums text-muted-foreground">
							{progressValue.hechas}/{progressValue.total}
						</span>
					</div>
					<Progress
						value={progressValue.total > 0 ? (progressValue.hechas / progressValue.total) * 100 : 0}
					/>
				</>
			) : (
				<span>{t("Imágenes bajadas.")}</span>
			)}
			{failedCount > 0 && (
				<span className="text-amber-500">
					{t("No se han podido bajar {n} imágenes: se quedan en blanco hasta que las busques.", {
						n: failedCount,
					})}
				</span>
			)}
		</div>
	);
}
