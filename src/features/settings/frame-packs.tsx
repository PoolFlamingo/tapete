import { useCallback, useEffect, useState } from "react";
import type { PackInfo } from "@/bindings/PackInfo";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ORIGINAL_ID } from "@/features/design/original-frames";
import { DownloadableRows, OriginalsRow } from "@/features/design/resources-dialog";
import { call } from "@/lib/ipc";

/**
 * **Frame packs**, in Settings: the ones that are downloaded (the “Original” ones and those from
 * the packs repository, such as Balatro) with their button, and the extra content of those already
 * downloaded. It is the part of “Fonts, frames and symbols” from Design that mobile does not have
 * (that dialog is for tablet and computer): this way there is a fixed place to download them in any
 * form factor.
 */
export function FramePackSettings() {
	const { t } = useLang();
	const [packs, setPacks] = useState<PackInfo[] | null>(null);
	const reload = useCallback(() => {
		call("packs_list", {})
			.then(setPacks)
			.catch(() => setPacks([]));
	}, []);
	useEffect(() => reload(), [reload]);
	if (packs === null)
		return (
			<Icon icon="lucide:loader-2" className="m-3 size-4 animate-spin text-muted-foreground" />
		);
	const hasOriginal = packs.some((p) => p.id === ORIGINAL_ID);
	return (
		<ul className="flex flex-col divide-y rounded-lg border">
			{hasOriginal ? (
				<li className="flex items-center gap-2.5 px-3 py-2">
					<div className="min-w-0 flex-1 truncate text-xs font-medium">
						{t("Original (Card Conjurer)")}
					</div>
					<span className="flex items-center gap-1 text-[10px] text-muted-foreground">
						<Icon icon="lucide:check" className="size-3" />
						{t("Downloaded")}
					</span>
				</li>
			) : (
				<OriginalsRow alTerminar={reload} />
			)}
			<DownloadableRows alTerminar={reload} />
		</ul>
	);
}
