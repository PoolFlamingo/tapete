import type { ListPrices } from "@/bindings/ListPrices";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useCurrency } from "@/features/stats/currency";
import { CurrencyToggle } from "@/features/stats/currency-toggle";
import { CardList } from "@/features/stats/parts";
import { PriceList } from "@/features/stats/prices";
import { currencyFormat } from "@/features/stats/texts";
import { cn } from "@/lib/utils";

/** The total of a list in the chosen currency, or `null` while it is not known. */
export function useListTotal(p: ListPrices | null | undefined): string | null {
	const { lang } = useLang();
	const currency = useCurrency((c) => c.currency);
	if (!p) return null;
	return currencyFormat(lang, currency).format(
		currency === "eur" ? p.prices.totalEur : p.prices.totalUsd,
	);
}

/**
 * The price breakdown of a game list: the same figures and table as the statistics' «Prices»
 * tab, over the list's cards.
 */
export function ListPricesDialog({
	isOpen,
	onClose,
	name,
	prices,
	error,
	onRefresh,
}: {
	isOpen: boolean;
	onClose: () => void;
	/** The list's name (it may still be empty in the editor). */
	name: string;
	prices: ListPrices | null;
	error: unknown;
	/** «Update prices»: asks Scryfall for every price of the lists again. */
	onRefresh: () => void;
}) {
	const { t, message } = useLang();
	const currency = useCurrency((c) => c.currency);
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			{isOpen && (
				<AdaptiveDialog
					className={cn(
						"flex h-[80vh] flex-col sm:max-w-2xl",
						"[&_button[data-slot=tooltip-trigger]]:text-xs",
					)}
					unsavedChanges={false}
				>
					<DialogHeader className="pr-6">
						<DialogTitle>{t("Price breakdown")}</DialogTitle>
						<DialogDescription className="text-xs">{name || t("New game list")}</DialogDescription>
					</DialogHeader>
					<div className="flex justify-end">
						<CurrencyToggle />
					</div>
					<DialogBody>
						{error !== null ? (
							<p className="py-6 text-center text-xs text-destructive">{message(error)}</p>
						) : !prices ? (
							<div className="flex items-center justify-center gap-2 py-6 text-xs text-muted-foreground">
								<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
								{t("Reading card data…")}
							</div>
						) : (
							<div className="flex flex-col gap-2.5">
								<PriceList
									prices={prices.prices}
									copies={prices.cards}
									coin={currency}
									selectable={false}
									onRefresh={onRefresh}
								/>
								{prices.unknownCards.length > 0 && (
									<CardList
										title={t("No Scryfall data (unlinked custom cards): not counted")}
										cards={prices.unknownCards}
										selectable={false}
									/>
								)}
							</div>
						)}
					</DialogBody>
				</AdaptiveDialog>
			)}
		</Dialog>
	);
}
