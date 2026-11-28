import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ScrollRootContext, useVisible } from "@/features/preview/visibility";
import { viewHistoryReplay } from "@/features/table/replay";
import { thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { DeckGames } from "./deck-games";
import { COVER_WIDTH } from "./grid-view";
import {
	ColorIdentityPips,
	colorsName,
	DECK_KINDS,
	LanguageNames,
	TagChip,
	useDateFormat,
	useMoney,
} from "./parts";
import { useLibrary } from "./store";

/**
 * Las propiedades de un deck en la biblioteca: nombre, etiquetas, notas y la
 * carta de la portada, con un resumen de lo que lleva.
 */
export function PropertiesDialog({
	id,
	onCerrar: onClose,
	onNuevaEtiqueta: onNewTag,
}: {
	id: string | null;
	onCerrar: () => void;
	onNuevaEtiqueta: (deckIds: string[]) => void;
}) {
	const { t, mensaje: message } = useLang();
	const deck = useLibrary((s) => s.decks?.find((d) => d.id === id) ?? null);
	const det = useLibrary((s) => (id ? s.detalles[id] : undefined));
	const tags = useLibrary((s) => s.etiquetas);
	const formatDate = useDateFormat();
	const money = useMoney();
	const deckName = useDeckName();
	const [name, setName] = useState("");
	const [notes, setNotes] = useState("");
	const [cover, setCover] = useState<string | null>(null);
	const [cards, setCards] = useState<DeckCard[] | null>(null);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);

	// Al abrir: lo guardado y las cartas (para elegir portada).
	useEffect(() => {
		if (!id) return;
		const d = useLibrary.getState().decks?.find((x) => x.id === id);
		setName(deckName(d?.name ?? ""));
		setNotes(d?.notes ?? "");
		setCover(d?.coverCardId ?? null);
		setCards(null);
		call("deck_peek", { id })
			.then((x) => setCards(x.cards))
			.catch((e) => toast.error(message(e)));
	}, [id, message, deckName]);

	// Una carta por imagen (las copias tienen la misma).
	const options = useMemo(() => {
		const seenIds = new Set<string>();
		return (cards ?? []).filter((c) => {
			const b = c.front?.blob;
			if (!b || seenIds.has(b)) return false;
			seenIds.add(b);
			return true;
		});
	}, [cards]);

	if (!deck) return null;
	const firstId = options[0]?.id ?? null;
	const chosen = cover && options.some((c) => c.id === cover) ? cover : firstId;

	const save = async () => {
		const b = useLibrary.getState();
		try {
			const clean = name.trim();
			if (clean && clean !== deck.name) {
				await call("deck_rename", { id: deck.id, name: clean });
				if (deck.id === useDeck.getState().deck?.id)
					useDeck.getState().setSinHistorial({ name: clean });
			}
			if (notes.trim() !== deck.notes) await call("deck_notes_set", { id: deck.id, notes: notes });
			const next = cover === firstId ? null : cover;
			if (next !== deck.coverCardId) await call("deck_cover_set", { id: deck.id, card: next });
			await b.refrescar();
			onClose();
		} catch (e) {
			toast.error(message(e));
		}
	};

	return (
		<Dialog open={id !== null} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-2xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Propiedades del deck")}</DialogTitle>
				</DialogHeader>
				<Tabs defaultValue="propiedades" className="flex min-h-0 flex-1 flex-col gap-3">
					<TabsList>
						<TabsTrigger value="propiedades" className="text-xs">
							{t("Propiedades")}
						</TabsTrigger>
						<TabsTrigger value="partidas" className="text-xs">
							{t("Partidas")}
						</TabsTrigger>
					</TabsList>
					<TabsContent value="propiedades" className="flex min-h-0 flex-1 flex-col gap-3">
						<DialogCuerpo>
							<div className="grid gap-4 sm:grid-cols-[1fr_220px]">
								<div className="flex min-w-0 flex-col gap-3">
									<label className="flex flex-col gap-1 text-xs">
										<span className="text-muted-foreground">{t("Nombre")}</span>
										<Input
											value={name}
											onChange={(e) => setName(e.target.value)}
											className="text-sm"
										/>
									</label>
									<div className="flex flex-col gap-1 text-xs">
										<span className="text-muted-foreground">{t("Etiquetas")}</span>
										<div className="flex flex-wrap gap-1.5">
											{tags.map((tag) => {
												const has = deck.tags.includes(tag.id);
												return (
													<button
														type="button"
														key={tag.id}
														onClick={() =>
															void useLibrary
																.getState()
																.etiquetar([deck.id], has ? [] : [tag.id], has ? [tag.id] : [])
														}
														className={cn(
															"rounded-full transition-opacity",
															!has && "opacity-40 hover:opacity-80",
														)}
													>
														<TagChip tag={tag} className="text-[11px]" />
													</button>
												);
											})}
											<Button
												size="xs"
												variant="outline"
												className="h-5 rounded-full px-2 text-[10px]"
												onClick={() => onNewTag([deck.id])}
											>
												<Icon icon="lucide:plus" />
												{t("Nueva")}
											</Button>
										</div>
									</div>
									<label className="flex flex-col gap-1 text-xs">
										<span className="text-muted-foreground">{t("Notas")}</span>
										<textarea
											value={notes}
											maxLength={4000}
											onChange={(e) => setNotes(e.target.value)}
											rows={4}
											placeholder={t("Para qué es, qué falta por imprimir, con quién se juega…")}
											className="min-h-20 resize-y rounded-md border border-input bg-transparent px-2.5 py-2 text-xs shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 dark:bg-input/30"
										/>
									</label>
									<div className="flex flex-col gap-1 text-xs">
										<span className="text-muted-foreground">{t("Portada")}</span>
										<ScrollArea
											className="rounded-lg border"
											viewportClassName="max-h-48"
											onViewportChange={setViewport}
										>
											<ScrollRootContext.Provider value={viewport}>
												{cards === null ? (
													<div className="flex h-24 items-center justify-center text-muted-foreground">
														<Icon icon="lucide:layers" className="size-5 animate-pulse" />
													</div>
												) : (
													<div className="grid grid-cols-[repeat(auto-fill,minmax(56px,1fr))] gap-1.5 p-1.5">
														{options.map((c) => (
															<CoverOption
																key={c.id}
																carta={c}
																elegida={c.id === chosen}
																onElegir={() => setCover(c.id)}
															/>
														))}
													</div>
												)}
											</ScrollRootContext.Provider>
										</ScrollArea>
									</div>
								</div>
								<Overview
									filas={[
										[
											t("Cartas"),
											det
												? `${det.deckSize}${det.tokens ? ` + ${det.tokens}` : ""}`
												: String(deck.cardCount),
										],
										[t("Clase"), det ? t(DECK_KINDS[det.kind]) : "…"],
										[
											t("Colores"),
											det ? (
												<span
													key="colores"
													className="flex flex-wrap items-center justify-end gap-x-1.5 gap-y-0.5"
												>
													<ColorIdentityPips colores={det.colorIdentity} />
													{t(colorsName(det.colorIdentity))}
												</span>
											) : (
												"…"
											),
										],
										[t("Tierras"), det ? String(det.lands) : "…"],
										[t("Coste medio"), det ? det.averageCmc.toFixed(2) : "…"],
										[
											t("Precio estimado"),
											det
												? money(det.priceEur ?? det.priceUsd, det.priceEur !== null ? "EUR" : "USD")
												: "…",
										],
										[
											t("Idioma"),
											det || deck.langOverride ? (
												<LanguageNames key="idioma" deck={deck} det={det} />
											) : (
												"…"
											),
										],
										[
											t("Imágenes propias"),
											det ? `${det.custom} (${det.customLinked} ${t("vinculadas")})` : "…",
										],
										[
											t("Diseñadas"),
											det ? `${det.designed} (${det.designedReady} ${t("listas")})` : "…",
										],
										[t("Doble cara"), det ? String(det.dfc) : "…"],
										[t("Creado"), formatDate(deck.createdAt)],
										[t("Modificado"), formatDate(deck.updatedAt)],
										[t("Abierto"), formatDate(deck.openedAt)],
									]}
								/>
							</div>
						</DialogCuerpo>
						<DialogFooter>
							<Button size="sm" variant="outline" onClick={onClose}>
								{t("Cancelar")}
							</Button>
							<Button size="sm" onClick={() => void save()} disabled={!name.trim()}>
								{t("Guardar")}
							</Button>
						</DialogFooter>
					</TabsContent>
					<TabsContent value="partidas" className="flex min-h-0 flex-1 flex-col gap-3">
						<DeckGames
							deckId={deck.id}
							onVerRepeticion={(game) => void viewHistoryReplay(game).then((ok) => ok && onClose())}
						/>
						<DialogFooter>
							<Button size="sm" variant="outline" onClick={onClose}>
								{t("Cerrar")}
							</Button>
						</DialogFooter>
					</TabsContent>
				</Tabs>
			</AdaptiveDialog>
		</Dialog>
	);
}

function Overview({ filas: rows }: { filas: [string, React.ReactNode][] }) {
	return (
		<dl className="flex flex-col gap-1.5 rounded-lg border bg-card/40 p-2.5 text-xs">
			{rows.map(([k, v]) => (
				<div key={k} className="flex items-baseline justify-between gap-2">
					<dt className="shrink-0 text-muted-foreground">{k}</dt>
					<dd className={cn("min-w-0 text-right", typeof v === "string" && "truncate")}>{v}</dd>
				</div>
			))}
		</dl>
	);
}

function CoverOption({
	carta: card,
	elegida: chosen,
	onElegir: onChoose,
}: {
	carta: DeckCard;
	elegida: boolean;
	onElegir: () => void;
}) {
	const [ref, setRef] = useState<HTMLButtonElement | null>(null);
	const visible = useVisible(ref);
	return (
		<button
			ref={setRef}
			type="button"
			onClick={onChoose}
			className={cn(
				"relative aspect-[63/88] overflow-hidden rounded-[4px] bg-muted ring-offset-1 ring-offset-background",
				chosen ? "ring-2 ring-primary" : "opacity-80 hover:opacity-100",
			)}
		>
			{visible && card.front && (
				<img
					src={thumbnailUrl(card.front.blob, COVER_WIDTH, 146)}
					alt={card.meta.name}
					loading="lazy"
					draggable={false}
					className="size-full object-cover"
				/>
			)}
			{chosen && (
				<span className="absolute right-0.5 bottom-0.5 rounded-full bg-primary p-0.5 text-primary-foreground">
					<Icon icon="lucide:check" className="size-2.5" />
				</span>
			)}
		</button>
	);
}
