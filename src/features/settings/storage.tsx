import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CacheStats } from "@/bindings/CacheStats";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { megabytes } from "@/features/export/actions";
import { FreeSpaceDialog } from "@/features/library/free-space-dialog";
import { call } from "@/lib/ipc";

/**
 * **Storage**, in Settings: what the thumbnail cache takes up (it is regenerated on its own) and
 * “Free up space” (`FreeSpaceDialog`). They are the same actions as in the list panel and the
 * Library, together where people look for them.
 */
export function StorageSettings() {
	const { t, mensaje: message } = useLang();
	const [cache, setCache] = useState<CacheStats | null>(null);
	const [confirm, setConfirm] = useState(false);
	const [freeing, setFreeing] = useState(false);
	const reload = () =>
		call("cache_stats", {})
			.then(setCache)
			.catch(() => setCache(null));
	useEffect(() => {
		void reload();
	}, []);

	return (
		<div className="flex flex-col gap-2.5 rounded-lg border p-2.5">
			<span className="flex items-center gap-2 text-xs font-medium">
				<Icon icon="lucide:hard-drive" className="size-3.5" />
				{t("Storage")}
			</span>
			<div className="flex flex-wrap items-center justify-between gap-2.5 text-xs">
				<span className="text-muted-foreground">
					{cache
						? t("Thumbnail cache: {mb}", { mb: megabytes(cache.bytes) })
						: t("Thumbnail cache")}
				</span>
				<Button size="xs" variant="outline" onClick={() => setConfirm(true)}>
					<Icon icon="lucide:trash-2" />
					{t("Clear thumbnail cache")}
				</Button>
			</div>
			<div className="flex flex-wrap items-center justify-between gap-2.5 text-xs">
				<span className="text-muted-foreground">
					{t("Delete unused images and optimize those in your decks.")}
				</span>
				<Button size="xs" variant="outline" onClick={() => setFreeing(true)}>
					<Icon icon="lucide:hard-drive-download" />
					{t("Free up space")}
				</Button>
			</div>
			<FreeSpaceDialog abierto={freeing} onCerrar={() => setFreeing(false)} />
			<ConfirmDialog
				abierto={confirm}
				onCerrar={() => setConfirm(false)}
				titulo={t("Clear the thumbnail cache?")}
				descripcion={t(
					"It takes {mb} in {n} files. They're regenerated when viewed. Your decks' images aren't touched.",
					{ mb: megabytes(cache?.bytes ?? 0), n: cache?.files ?? 0 },
				)}
				accion={t("Clear")}
				onConfirmar={() => {
					call("cache_clear", {})
						.then((r) => {
							toast.success(t("Cache cleared ({mb})", { mb: megabytes(r.bytes) }));
							void reload();
						})
						.catch((e) => toast.error(message(e)));
				}}
			/>
		</div>
	);
}
