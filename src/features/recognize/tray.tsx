/**
 * La bandeja de «Identificar por foto»: una fila por foto (o por carta que
 * reconoce el escáner) con la foto enderezada, la impresión propuesta al lado
 * para compararlas, cómo se supo, un selector para corregirla y, en el modo
 * deck, las copias. La comparten el diálogo y el escáner en vivo.
 */
import type { CardSummary } from "@/bindings/CardSummary";
import { NumberField, SelectField, type SelectOption } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { searchUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useRecognize } from "@/stores/recognize-store";
import { useSearch } from "@/stores/search-store";
import { chosenCard, itemOptions, type RecognizedItem } from "./logic";

/** Cuántas impresiones se ofrecen en el selector (las más parecidas primero). */
const MAX_OPTIONS = 40;

function cardLabel(c: CardSummary): string {
	const language = c.lang && c.lang !== "en" ? ` · ${c.lang.toUpperCase()}` : "";
	return `${c.printedName ?? c.name} · ${c.set.toUpperCase()} ${c.collectorNumber}${language}`;
}

export function Tray({
	items,
	compacta: compact = false,
}: {
	items: RecognizedItem[];
	compacta?: boolean;
}) {
	return (
		<ul className="flex flex-col gap-1.5 p-1">
			{items.map((i) => (
				<GameRow key={i.clave} item={i} compacta={compact} />
			))}
		</ul>
	);
}

function GameRow({ item, compacta: compact }: { item: RecognizedItem; compacta: boolean }) {
	const { t, mensaje: message } = useLang();
	const mode = useRecognize((s) => s.modo);
	const r = item.reconocida;
	const chosen = chosenCard(item);
	const remove = () => useRecognize.getState().quitar(item.clave);

	const winMethod = (() => {
		if (!r) return "";
		if (!chosen) return t("Not recognised: choose the card.");
		if (r.confianza === "probable") return t("Check it: the name wasn't read completely.");
		switch (r.por) {
			case "pie":
				return t("Exact: from the set and number in the footer.");
			case "imagen":
				return t("From the illustration: check the printing.");
			default:
				return t("From the name only: choose the printing.");
		}
	})();
	const notice = !chosen || r?.confianza === "probable";

	const all = itemOptions(item);
	const printingCount = r?.impresiones.length ?? 0;
	const ops: SelectOption<string>[] = all
		.filter((_, i) => i < MAX_OPTIONS || all[i].id === item.elegida)
		.map((c) => ({
			valor: c.id,
			etiqueta: cardLabel(c),
			grupo: all.indexOf(c) < printingCount ? t("Printings") : t("Other cards"),
		}));

	return (
		<li className="flex items-start gap-2.5 rounded-lg border bg-card p-2">
			<div className="flex shrink-0 gap-1">
				{r?.miniatura ? (
					<img src={r.miniatura} alt={t("Photo")} className="w-12 rounded-sm object-contain" />
				) : (
					<div className="flex aspect-[63/88] w-12 items-center justify-center rounded-sm bg-muted">
						{item.estado === "leyendo" ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:image-off" className="size-4 text-muted-foreground" />
						)}
					</div>
				)}
				{chosen?.thumb && !compact && (
					<img
						src={searchUrl(chosen.thumb)}
						alt={chosen.name}
						className="w-12 rounded-sm object-contain"
					/>
				)}
			</div>
			<div className="flex min-w-0 flex-1 flex-col gap-1">
				{item.estado === "leyendo" ? (
					<p className="truncate text-xs text-muted-foreground">
						{item.nombre ? `${item.nombre} · ` : ""}
						{t("Reading the card…")}
					</p>
				) : item.estado === "fallo" ? (
					<p className="text-xs text-destructive">
						{item.nombre ? `${item.nombre}: ` : ""}
						{message(item.error)}
					</p>
				) : (
					<>
						<p className="truncate text-xs font-medium">
							{chosen ? (chosen.printedName ?? chosen.name) : t("Not recognised")}
						</p>
						<p
							className={cn(
								"text-[11px]",
								notice ? "text-amber-600 dark:text-amber-400" : "text-muted-foreground",
							)}
						>
							{winMethod}
						</p>
						{ops.length > 0 && (
							<SelectField
								valor={item.elegida ?? ""}
								opciones={ops}
								onChange={(id) => useRecognize.getState().elegir(item.clave, id)}
								ancho="w-full max-w-80"
								ariaLabel={t("Card")}
							/>
						)}
					</>
				)}
			</div>
			<div className="flex shrink-0 flex-col items-end gap-1">
				<WithTooltip content={t("Remove")}>
					<Button size="icon-sm" variant="ghost" aria-label={t("Remove")} onClick={remove}>
						<Icon icon="lucide:x" />
					</Button>
				</WithTooltip>
				{item.estado === "listo" && chosen && mode.tipo === "deck" && (
					<NumberField
						valor={item.cantidad}
						onChange={(v) => useRecognize.getState().cantidad(item.clave, v ?? 1)}
						min={1}
						max={99}
						paso={1}
						ancho="w-14"
						ariaLabel={t("Copies")}
					/>
				)}
				{item.estado === "listo" && chosen && mode.tipo === "buscar" && (
					<WithTooltip content={t("View card details")}>
						<Button
							size="icon-sm"
							variant="outline"
							aria-label={t("View card details")}
							onClick={() => useSearch.getState().abrirFicha(chosen.id)}
						>
							<Icon icon="lucide:info" />
						</Button>
					</WithTooltip>
				)}
			</div>
		</li>
	);
}
