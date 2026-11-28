import type { OpStatus } from "@/bindings/OpStatus";
import type { PackageInfo } from "@/bindings/PackageInfo";
import type { PackageMode } from "@/bindings/PackageMode";
import type { TransferResult } from "@/bindings/TransferResult";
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
 * each option weighs. `withoutProxiesNote`: what happens to whoever receives it.
 */
export function ModePicker({
	mode,
	onChange: onUpdate,
	info,
	withoutProxiesNote,
}: {
	mode: PackageMode;
	onChange: (m: PackageMode) => void;
	info?: PackageInfo;
	withoutProxiesNote: string;
}) {
	const { t, lang } = useLang();
	const sizeLabel = (m: PackageMode) => formatBytes(packageSize(info, m), lang);
	return (
		<>
			<ToggleGroup
				type="single"
				variant="outline"
				size="sm"
				value={mode}
				onValueChange={(v) => v && onUpdate(v as PackageMode)}
				className="w-full flex-wrap"
			>
				<ToggleGroupItem value="optimized" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info ? t("Optimized ({size})", { size: `≈ ${sizeLabel("optimized")}` }) : t("Optimized")}
				</ToggleGroupItem>
				<ToggleGroupItem value="original" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info
						? t("Original quality ({size})", { size: sizeLabel("original") })
						: t("Original quality")}
				</ToggleGroupItem>
				<ToggleGroupItem value="withoutProxies" className="h-auto min-h-7 flex-1 px-2 py-1 text-xs">
					{info
						? t("Without proxies ({size})", { size: sizeLabel("withoutProxies") })
						: t("Without proxies")}
				</ToggleGroupItem>
			</ToggleGroup>
			<p className="text-[11px] leading-snug text-muted-foreground">
				{mode === "optimized"
					? t(
							"Your own images and designs are sent compressed so they weigh far less. It doesn't show in print and your originals don't change.",
						)
					: mode === "original"
						? t("Your own images and designs are sent as they are, uncompressed.")
						: withoutProxiesNote}
			</p>
		</>
	);
}

const ICONS: Record<OpStatus, { icon: string; className: string }> = {
	done: { icon: "lucide:check", className: "text-emerald-500" },
	rejected: { icon: "lucide:minus", className: "text-muted-foreground" },
	failed: { icon: "lucide:x", className: "text-destructive" },
};

/** What happened to each deck. `onAbrir` (only when receiving): the “Open” button. */
export function Results({
	results,
	onOpen,
}: {
	results: TransferResult[];
	onOpen?: (r: TransferResult) => void;
}) {
	const { t, message } = useLang();
	if (results.length === 0) return null;
	return (
		<ul className="flex flex-col gap-1 p-1">
			{results.map((r, i) => {
				const ic = ICONS[r.state];
				const detail =
					r.state === "rejected"
						? t("Not received")
						: r.state === "failed"
							? errorText(r.error, t, message)
							: r.replaced
								? t("Replaced")
								: t("Saved");
				return (
					<li key={i} className="flex items-center gap-2 rounded-lg border px-2 py-1.5">
						<Icon icon={ic.icon} className={cn("size-4 shrink-0", ic.className)} />
						<div className="min-w-0 flex-1">
							<div className="truncate font-medium">{r.name}</div>
							<div className="text-muted-foreground">{detail}</div>
						</div>
						{onOpen && r.state === "done" && r.deckId && (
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
	progress: progressValue,
	failed: failedCount,
}: {
	progress: ImageDownloadProgress | null;
	failed: number;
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
							{progressValue.doneCount}/{progressValue.total}
						</span>
					</div>
					<Progress
						value={
							progressValue.total > 0 ? (progressValue.doneCount / progressValue.total) * 100 : 0
						}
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
