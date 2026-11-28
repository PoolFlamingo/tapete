import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

/**
 * **Lo que se ve mientras algo carga, o si no se pudo**: un giro y su texto,
 * o el error con «Reintentar». Guarda el alto (`className`) para que la lista
 * que viene después no haga saltar el diálogo.
 */
export function LoadState({
	error,
	onReintentar: onRetry,
	className,
}: {
	/** El error de la última carga (`null`: cargando). */
	error: unknown;
	onReintentar: () => void;
	className?: string;
}) {
	const { t, mensaje: message } = useLang();
	return (
		<div
			className={cn(
				"flex flex-col items-center justify-center gap-2.5 text-xs text-muted-foreground",
				className,
			)}
		>
			{error ? (
				<>
					<p className="text-center text-destructive">{message(error)}</p>
					<Button size="sm" variant="outline" onClick={onRetry}>
						<Icon icon="lucide:refresh-cw" className="size-4" />
						{t("Reintentar")}
					</Button>
				</>
			) : (
				<>
					<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
					{t("Cargando…")}
				</>
			)}
		</div>
	);
}
