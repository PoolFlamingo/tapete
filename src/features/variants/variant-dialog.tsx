import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { cardById } from "@/features/preview/card-actions";
import { ScrollRootContext } from "@/features/preview/visibility";
import { searchUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { CardGrid } from "./card-grid";
import { fetchCard } from "./fetch-card";
import { languageForRust, SearchFilters } from "./filters";

/**
 * «Cambiar variante»: todas las impresiones de la carta (filtros de idioma y
 * alta resolución), una vista grande de la elegida y reemplazar solo esta
 * copia o todas las del mismo nombre.
 */
export function VariantDialog() {
	const dialog = useUi((s) => s.dialogo);
	const id = dialog?.tipo === "variante" ? dialog.id : null;
	const card = id ? cardById(id) : undefined;
	return (
		<Dialog open={!!card} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{card && <Content carta={card} />}
		</Dialog>
	);
}

/** La carta nueva conserva lo que es de la copia: id, fijado, retoques y un reverso elegido. */
function replaceCard(previous: DeckCard, created: DeckCard): DeckCard {
	return {
		...created,
		id: previous.id,
		locked: previous.locked,
		edits: previous.edits,
		back: previous.back.kind === "custom" ? previous.back : created.back,
	};
}

function Content({ carta: card }: { carta: DeckCard }) {
	const { t, mensaje: message } = useLang();
	const [lang, setLang] = useState(card.meta.lang ?? "any");
	const [highRes, setHighRes] = useState(false);
	const [list, setList] = useState<CardSummary[] | null>(null);
	const [chosen, setChosen] = useState<CardSummary | null>(null);
	const [loading, setLoading] = useState(false);
	const [applying, setApplying] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const name = card.meta.name;
	const copies = useDeck((s) => s.deck?.cards.filter((c) => c.meta.name === name).length ?? 0);

	useEffect(() => {
		let isCurrent = true;
		setLoading(true);
		call("card_prints", { name: name, lang: languageForRust(lang), highresOnly: highRes })
			.then((r) => isCurrent && setList(r))
			.catch((e) => {
				if (!isCurrent) return;
				setList([]);
				if ((e as { code?: string }).code !== "NotFound") toast.error(message(e));
			})
			.finally(() => isCurrent && setLoading(false));
		return () => {
			isCurrent = false;
		};
	}, [name, lang, highRes, message]);

	const apply = async (all: boolean) => {
		if (!chosen) return;
		setApplying(true);
		try {
			const created = await fetchCard(chosen);
			useDeck
				.getState()
				.setCartas((cs) =>
					cs.map((c) =>
						c.id === card.id || (all && c.meta.name === name) ? replaceCard(c, created) : c,
					),
				);
			useUi
				.getState()
				.anunciar(
					all
						? t("Variante cambiada en todas las copias de {carta}", { carta: name })
						: t("Variante cambiada"),
				);
			useUi.getState().abrir(null);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setApplying(false);
		}
	};

	return (
		<AdaptiveDialog className="flex max-h-[88vh] flex-col sm:max-w-5xl" ocupado={applying}>
			<DialogHeader>
				<DialogTitle>{t("Cambiar variante de {carta}", { carta: name })}</DialogTitle>
				<DialogDescription>
					{card.meta.set
						? t("Ahora: {set} {num}", {
								set: card.meta.set.toUpperCase(),
								num: card.meta.collectorNumber ?? "",
							})
						: ""}
				</DialogDescription>
			</DialogHeader>
			<div data-filtro="">
				<SearchFilters lang={lang} onLang={setLang} altaRes={highRes} onAltaRes={setHighRes} />
			</div>
			<div className="flex min-h-0 flex-1 gap-4">
				<DialogCuerpo className="min-h-72 flex-1" onViewportChange={setViewport}>
					<ScrollRootContext.Provider value={viewport}>
						{loading && !list ? (
							<div className="flex justify-center py-16">
								<Icon
									icon="lucide:loader-2"
									className="size-5 animate-spin text-muted-foreground"
								/>
							</div>
						) : list && list.length === 0 ? (
							<p className="py-16 text-center text-xs text-muted-foreground">
								{t("No hay impresiones con esos filtros.")}
							</p>
						) : (
							<CardGrid
								cartas={list ?? []}
								elegidas={new Set(chosen ? [chosen.id] : [])}
								onElegir={(c) => setChosen(c)}
								onDoble={(c) => {
									setChosen(c);
								}}
							/>
						)}
					</ScrollRootContext.Provider>
				</DialogCuerpo>
				<div className="hidden w-64 shrink-0 flex-col gap-2 md:flex">
					<div className="aspect-[63/88] w-full overflow-hidden rounded-carta bg-muted">
						{chosen?.thumb && (
							<img src={searchUrl(chosen.thumb)} alt="" className="size-full object-cover" />
						)}
					</div>
					{chosen && (
						<div className="text-xs">
							<div className="font-medium">{chosen.printedName ?? chosen.name}</div>
							<div className="text-muted-foreground">
								{chosen.setName} · {chosen.set.toUpperCase()} {chosen.collectorNumber} ·{" "}
								{chosen.lang}
							</div>
						</div>
					)}
				</div>
			</div>
			<DialogFooter>
				{/* Con una sola copia, «todas» y «solo esta» son lo mismo. */}
				{copies > 1 && (
					<Button
						size="sm"
						variant="outline"
						onClick={() => apply(true)}
						disabled={!chosen || applying}
					>
						<Icon icon="lucide:replace-all" />
						{t("Reemplazar las {n} copias", { n: copies })}
					</Button>
				)}
				<Button size="sm" onClick={() => apply(false)} disabled={!chosen || applying}>
					{applying ? (
						<Icon icon="lucide:loader-2" className="animate-spin" />
					) : (
						<Icon icon="lucide:replace" />
					)}
					{t("Reemplazar solo esta")}
				</Button>
			</DialogFooter>
		</AdaptiveDialog>
	);
}
