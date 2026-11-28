import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

/**
 * **What you see while something loads, or when it could not**: a spinner and its text, or
 * the error with “Retry”. It keeps its height (`className`) so that the list that comes
 * next does not make the dialog jump.
 */
export function LoadState({
	error,
	onReintentar: onRetry,
	className,
}: {
	/** The error of the last load (`null`: loading). */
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
						{t("Retry")}
					</Button>
				</>
			) : (
				<>
					<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
					{t("Loading…")}
				</>
			)}
		</div>
	);
}
