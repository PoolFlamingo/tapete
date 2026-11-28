import { useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField } from "@/components/fields";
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
import { Input } from "@/components/ui/input";
import { scryfallIdOf } from "@/features/design/groups";
import { cardById } from "@/features/preview/card-actions";
import { ScrollRootContext } from "@/features/preview/visibility";
import { RecognizeButton } from "@/features/recognize/recognize-button";
import { insertCards, newId, removeEntries } from "@/lib/deck-ops";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { CardGrid } from "./card-grid";
import { fetchCard } from "./fetch-card";
import { languageForRust, SearchFilters } from "./filters";
import { useSuggestions } from "./suggestions";

/**
 * «Añadir carta»: buscar en Scryfall (con su sintaxis o por nombre, con
 * autocompletado), elegir impresión y cantidad, y añadirla al final o en la
 * casilla desde la que se abrió. Con `cambiar` (el id de una carta del deck)
 * es «Cambiar carta»: la elegida sustituye a esa copia o a todas las de su
 * misma carta, y no se elige cantidad.
 */
export function AddCardDialog() {
	const dialog = useUi((s) => s.dialogo);
	const isOpen = dialog?.tipo === "anadir";
	const en = dialog?.tipo === "anadir" ? dialog.en : undefined;
	const hole = dialog?.tipo === "anadir" ? dialog.hueco : undefined;
	const change = dialog?.tipo === "anadir" ? dialog.cambiar : undefined;
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content en={en} hueco={hole} cambiar={change} />}
		</Dialog>
	);
}

function Content({
	en,
	hueco: hole,
	cambiar: change,
}: {
	en?: number;
	hueco?: string;
	cambiar?: string;
}) {
	const { t, mensaje: message } = useLang();
	const { tactil: isTouch } = useFormFactor();
	const previous = change ? cardById(change) : undefined;
	const previousScryfallId = previous ? scryfallIdOf(previous) : null;
	// Las copias de la misma carta (con esta), para «cambiar todas».
	const copies = useDeck((s) =>
		previousScryfallId
			? (s.deck?.cards.filter((c) => scryfallIdOf(c) === previousScryfallId).length ?? 0)
			: 0,
	);
	const deckLanguage = useUi((s) => s.lang);
	const [q, setQ] = useState("");
	const [suggestions, setSuggestions] = useSuggestions(q);
	const [lang, setLang] = useState(deckLanguage === "en" ? "any" : deckLanguage);
	const [highRes, setHighRes] = useState(false);
	const [results, setResults] = useState<CardSummary[] | null>(null);
	const [chosen, setChosen] = useState<CardSummary | null>(null);
	const [quantity, setQuantity] = useState(1);
	const [searching, setSearching] = useState(false);
	const [adding, setAdding] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);

	const search = async (text: string, exact = false) => {
		const query = exact ? `!"${text.replace(/"/g, "")}"` : text.trim();
		if (!query) return;
		setSuggestions([]);
		setSearching(true);
		setChosen(null);
		try {
			const r = exact
				? await call("card_prints", {
						name: text,
						lang: languageForRust(lang),
						highresOnly: highRes,
					})
				: await call("card_search", {
						q: query,
						lang: languageForRust(lang),
						highresOnly: highRes,
					});
			setResults(r);
			if (r.length === 1) setChosen(r[0]);
		} catch (e) {
			setResults([]);
			const code = (e as { code?: string }).code;
			if (code !== "NotFound") toast.error(message(e));
		} finally {
			setSearching(false);
		}
	};

	const add = async (c: CardSummary | null = chosen) => {
		if (!c) return;
		setAdding(true);
		try {
			const base = await fetchCard(c);
			const freshCards = Array.from({ length: Math.max(1, quantity) }, (_, i) =>
				i === 0 ? base : { ...base, id: newId() },
			);
			// Un hueco en blanco se sustituye: la carta ocupa su posición.
			useDeck
				.getState()
				.setCartas((cs) => insertCards(hole ? removeEntries(cs, [hole]) : cs, freshCards, en));
			useUi
				.getState()
				.anunciar(t("{n} × {carta} añadida", { n: freshCards.length, carta: base.meta.name }));
			useUi.getState().abrir(null);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(false);
		}
	};

	/**
	 * Cambia la carta del deck por `c`: la copia (`todas`: también las demás
	 * de su misma carta) se queda con su sitio, lo fijado, la marca y un
	 * reverso propio; lo demás (retoques, diseño) era de la carta anterior.
	 */
	const substitute = async (all: boolean, c: CardSummary | null = chosen) => {
		if (!c || !previous) return;
		setAdding(true);
		try {
			const base = await fetchCard(c);
			useDeck.getState().setCartas((cs) =>
				cs.map((x) =>
					x.id === previous.id ||
					(all && previousScryfallId && scryfallIdOf(x) === previousScryfallId)
						? {
								...base,
								id: x.id,
								locked: x.locked,
								marca: x.marca,
								back: x.back.kind === "custom" ? x.back : base.back,
							}
						: x,
				),
			);
			useUi.getState().anunciar(t("Cambiada por {carta}", { carta: base.meta.name }));
			useUi.getState().abrir(null);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(false);
		}
	};

	return (
		<AdaptiveDialog className="flex max-h-[85vh] flex-col sm:max-w-4xl" ocupado={adding}>
			<DialogHeader>
				<DialogTitle>{previous ? t("Cambiar carta") : t("Añadir carta")}</DialogTitle>
				<DialogDescription>
					{previous
						? t("Busca la carta que sustituye a esta. Doble clic para cambiar solo esta copia.")
						: isTouch
							? t(
									"Busca por nombre o con la sintaxis de Scryfall (t:dragon c:r). Toca las cartas que quieras y pulsa «Añadir».",
								)
							: t(
									"Busca por nombre o con la sintaxis de Scryfall (t:dragon c:r). Doble clic para añadir.",
								)}
				</DialogDescription>
			</DialogHeader>
			<div className="flex flex-col gap-2.5" data-filtro="">
				<div className="relative flex gap-1.5">
					<div className="relative flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-2 left-2 size-4 text-muted-foreground"
						/>
						<Input
							autoFocus
							value={q}
							onChange={(e) => setQ(e.target.value)}
							onKeyDown={(e) => e.key === "Enter" && void search(q)}
							placeholder={t("Nombre de la carta…")}
							className="h-8 pl-8 text-xs"
						/>
						{suggestions.length > 0 && (
							<div className="absolute inset-x-0 top-9 z-10 flex flex-col rounded-md border bg-popover p-1 shadow-lg">
								{suggestions.map((s) => (
									<button
										key={s}
										type="button"
										className="rounded-sm px-2 py-1 text-left text-xs hover:bg-accent"
										onClick={() => {
											setQ(s);
											void search(s, true);
										}}
									>
										{s}
									</button>
								))}
							</div>
						)}
					</div>
					<Button size="sm" onClick={() => search(q)} disabled={searching || !q.trim()}>
						{searching ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:search" />
						)}
						{t("Buscar")}
					</Button>
					{!previous && (
						<RecognizeButton
							modo={{ tipo: "deck", en, hueco: hole }}
							antes={() => useUi.getState().abrir(null)}
						/>
					)}
				</div>
				<SearchFilters lang={lang} onLang={setLang} altaRes={highRes} onAltaRes={setHighRes} />
			</div>
			<DialogCuerpo className="min-h-64" onViewportChange={setViewport}>
				<ScrollRootContext.Provider value={viewport}>
					{results === null ? (
						<p className="py-16 text-center text-xs text-muted-foreground">
							{t("Escribe un nombre y pulsa Enter.")}
						</p>
					) : results.length === 0 ? (
						<p className="py-16 text-center text-xs text-muted-foreground">
							{t("Sin resultados.")}
						</p>
					) : (
						<CardGrid
							cartas={results}
							elegidas={new Set(chosen ? [chosen.id] : [])}
							onElegir={(c) => setChosen(c)}
							onDoble={(c) => {
								setChosen(c);
								void (previous ? substitute(false, c) : add(c));
							}}
						/>
					)}
				</ScrollRootContext.Provider>
			</DialogCuerpo>
			<DialogFooter className="items-center">
				<span className="mr-auto truncate text-xs text-muted-foreground">
					{chosen
						? `${chosen.printedName ?? chosen.name} · ${chosen.set.toUpperCase()} ${chosen.collectorNumber}`
						: results
							? t("{n} resultados", { n: results.length })
							: ""}
				</span>
				{previous ? (
					<>
						{copies > 1 && (
							<Button
								size="sm"
								variant="outline"
								onClick={() => substitute(true)}
								disabled={!chosen || adding}
							>
								{t("Cambiar todas las copias")}
							</Button>
						)}
						<Button size="sm" onClick={() => substitute(false)} disabled={!chosen || adding}>
							{adding ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:repeat-2" />
							)}
							{t("Cambiar")}
						</Button>
					</>
				) : (
					<>
						{/* En móvil el pie va apilado: «Copias» y su campo, en una fila. */}
						<div className="flex items-center justify-between gap-2 sm:contents">
							<span className="text-xs">{t("Copias")}</span>
							<NumberField
								valor={quantity}
								onChange={(v) => setQuantity(Math.max(1, Math.round(v ?? 1)))}
								min={1}
								max={99}
								paso={1}
								ancho="w-16"
							/>
						</div>
						<Button size="sm" onClick={() => add()} disabled={!chosen || adding}>
							{adding ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:plus" />
							)}
							{t("Añadir")}
						</Button>
					</>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
