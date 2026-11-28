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
 * **Almacenamiento**, en Ajustes: lo que ocupa la caché de miniaturas (se
 * vuelve a generar sola) y «Liberar espacio» (`DialogoLiberar`).
 * Son las mismas acciones del panel de la lista y de la Biblioteca, juntas
 * donde se buscan.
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
				{t("Almacenamiento")}
			</span>
			<div className="flex flex-wrap items-center justify-between gap-2.5 text-xs">
				<span className="text-muted-foreground">
					{cache
						? t("Caché de miniaturas: {mb}", { mb: megabytes(cache.bytes) })
						: t("Caché de miniaturas")}
				</span>
				<Button size="xs" variant="outline" onClick={() => setConfirm(true)}>
					<Icon icon="lucide:trash-2" />
					{t("Limpiar caché de miniaturas")}
				</Button>
			</div>
			<div className="flex flex-wrap items-center justify-between gap-2.5 text-xs">
				<span className="text-muted-foreground">
					{t("Borrar las imágenes sin usar y optimizar las de tus decks.")}
				</span>
				<Button size="xs" variant="outline" onClick={() => setFreeing(true)}>
					<Icon icon="lucide:hard-drive-download" />
					{t("Liberar espacio")}
				</Button>
			</div>
			<FreeSpaceDialog abierto={freeing} onCerrar={() => setFreeing(false)} />
			<ConfirmDialog
				abierto={confirm}
				onCerrar={() => setConfirm(false)}
				titulo={t("¿Limpiar la caché de miniaturas?")}
				descripcion={t(
					"Ocupa {mb} en {n} ficheros. Se vuelven a generar al verlas. Las imágenes de tus decks no se tocan.",
					{ mb: megabytes(cache?.bytes ?? 0), n: cache?.files ?? 0 },
				)}
				accion={t("Limpiar")}
				onConfirmar={() => {
					call("cache_clear", {})
						.then((r) => {
							toast.success(t("Caché limpiada ({mb})", { mb: megabytes(r.bytes) }));
							void reload();
						})
						.catch((e) => toast.error(message(e)));
				}}
			/>
		</div>
	);
}
