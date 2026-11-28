import type { CardSummary } from "@/bindings/CardSummary";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { useLang } from "@/components/language-provider";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { encodeParams, NEUTRAL_EDITS, searchUrl, thumbnailUrl } from "@/lib/image-url";
import { useDeck } from "@/stores/deck-store";

/**
 * **Las dos cartas en grande**, una al lado de la otra: la imagen propia y la
 * de Scryfall propuesta, para comparar antes de vincular. Se abre al pulsar
 * cualquiera de las dos miniaturas de una fila.
 */
export function EnlargeCards({
	blob,
	original,
	onCerrar: onClose,
}: {
	/** La imagen propia (`null` = cerrado). */
	blob: string | null;
	original: CardSummary | null;
	onCerrar: () => void;
}) {
	const { t } = useLang();
	const settings = useDeck((s) => s.deck?.settings);
	return (
		<Dialog open={blob !== null} onOpenChange={(o) => !o && onClose()}>
			{blob !== null && (
				<AdaptiveDialog
					className="flex max-h-[94dvh] flex-col sm:max-w-5xl"
					cambiosSinGuardar={false}
				>
					<DialogHeader>
						<DialogTitle className="text-sm">{t("Comparar")}</DialogTitle>
						<DialogDescription className="text-xs">
							{original
								? `${original.printedName ?? original.name} · ${original.set.toUpperCase()} ${original.collectorNumber}`
								: t("Sin carta de Scryfall elegida.")}
						</DialogDescription>
					</DialogHeader>
					<div className="grid min-h-0 flex-1 grid-cols-2 gap-4">
						<SideColumn titulo={t("Tu carta")}>
							{settings && (
								<img
									src={thumbnailUrl(blob, encodeParams(settings, NEUTRAL_EDITS, false, 0), 745)}
									alt=""
									className="max-h-full max-w-full rounded-carta object-contain"
								/>
							)}
						</SideColumn>
						<SideColumn titulo={t("Scryfall")}>
							{original?.thumb ? (
								<img
									src={searchUrl(original.thumb)}
									alt=""
									className="max-h-full max-w-full rounded-carta object-contain"
								/>
							) : (
								<span className="text-xs text-muted-foreground">—</span>
							)}
						</SideColumn>
					</div>
				</AdaptiveDialog>
			)}
		</Dialog>
	);
}

function SideColumn({ titulo: title, children }: { titulo: string; children: React.ReactNode }) {
	return (
		<div className="flex min-h-0 flex-col items-center gap-1.5">
			<span className="text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
				{title}
			</span>
			<div className="flex h-[min(70dvh,880px)] w-full items-center justify-center">{children}</div>
		</div>
	);
}
