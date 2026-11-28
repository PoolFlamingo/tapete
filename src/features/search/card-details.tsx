import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CardDetails } from "@/bindings/CardDetails";
import type { CardDetailsFace } from "@/bindings/CardDetailsFace";
import type { CardRuling } from "@/bindings/CardRuling";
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
import { ScrollRootContext } from "@/features/preview/visibility";
import { CardGrid } from "@/features/variants/card-grid";
import { fetchCard } from "@/features/variants/fetch-card";
import { insertCards, newId } from "@/lib/deck-ops";
import { searchUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useSearch } from "@/stores/search-store";
import { FORMATS, RARITIES } from "./filters-panel";
import { TextWithSymbols } from "./mana-symbols";

/** A card's details: image, rules, legality, prices and printings. */
export function CardDetailsDialog() {
	const id = useSearch((s) => s.ficha);
	return (
		<Dialog
			open={id !== null}
			onOpenChange={(isOpen) => !isOpen && useSearch.getState().abrirFicha(null)}
		>
			{id !== null && <Content id={id} />}
		</Dialog>
	);
}

function Content({ id }: { id: string }) {
	const { t, mensaje: message } = useLang();
	const [details, setDetails] = useState<CardDetails | null>(null);
	const [failure, setFailure] = useState(false);
	const [rulings, setRulings] = useState<CardRuling[] | null>(null);
	const [printings, setPrintings] = useState<CardSummary[] | null>(null);
	const [face, setFace] = useState(0);
	const [copies, setCopies] = useState(1);
	const [adding, setAdding] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const open = useSearch((s) => s.abrirFicha);

	// When moving to another printing, the previous one stays on screen until it arrives.
	useEffect(() => {
		let isCurrent = true;
		setFailure(false);
		call("search_card_details", { id })
			.then((f) => {
				if (!isCurrent) return;
				setDetails(f);
				setFace(0);
			})
			.catch((e) => {
				if (!isCurrent) return;
				setFailure(true);
				toast.error(message(e));
			});
		return () => {
			isCurrent = false;
		};
	}, [id, message]);

	const name = details?.nombre ?? null;
	const language = details?.idioma ?? null;
	useEffect(() => {
		if (!name || !language) return;
		let isCurrent = true;
		setPrintings(null);
		// The ones in its language. Without them (or without network) the details are still valid: it
		// is only a list.
		call("card_prints", { name: name, lang: language, highresOnly: false })
			.then((r) => isCurrent && setPrintings(r.filter((c) => !c.fuente)))
			.catch(() => isCurrent && setPrintings([]));
		return () => {
			isCurrent = false;
		};
	}, [name, language]);

	// The rulings belong to the card, not to the printing: the first one is enough.
	useEffect(() => {
		if (!name) return;
		let isCurrent = true;
		setRulings(null);
		call("search_card_rulings", { id })
			.then((r) => isCurrent && setRulings(r))
			.catch(() => isCurrent && setRulings([]));
		return () => {
			isCurrent = false;
		};
	}, [name]);

	const addCards = async () => {
		if (!details) return;
		setAdding(true);
		try {
			const base = await fetchCard({ id: details.id });
			const fresh = Array.from({ length: Math.max(1, copies) }, (_, i) =>
				i === 0 ? base : { ...base, id: newId() },
			);
			useDeck.getState().setCartas((cs) => insertCards(cs, fresh));
			toast.success(t("{n} × {carta} added", { n: fresh.length, carta: base.meta.name }));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(false);
		}
	};

	const title = details ? (details.nombreImpreso ?? details.nombre) : t("Loading…");
	const shownFace = details?.caras[details.dobleCara ? face : 0];
	return (
		<AdaptiveDialog
			className="flex h-[88vh] flex-col sm:max-w-4xl"
			cambiosSinGuardar={false}
			ocupado={adding}
			// No focus on open: the first field is “Copies” and on mobile it would bring up the keyboard.
			onOpenAutoFocus={(e) => e.preventDefault()}
		>
			<DialogHeader>
				{/* `truncate` clips everything that goes outside the line: with the title's
				    `leading-none` it ate the strokes of the “y” or the “g”. */}
				<DialogTitle className="truncate leading-snug">{title}</DialogTitle>
				<DialogDescription className="truncate">
					{details
						? `${details.setNombre} · ${details.set.toUpperCase()} ${details.numero} · ${details.idioma.toUpperCase()}`
						: " "}
				</DialogDescription>
			</DialogHeader>
			<DialogCuerpo onViewportChange={setViewport}>
				<ScrollRootContext.Provider value={viewport}>
					{!details ? (
						<div className="flex justify-center py-16 text-muted-foreground">
							{failure ? (
								<p className="text-xs">{t("The card could not be loaded.")}</p>
							) : (
								<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
							)}
						</div>
					) : (
						<div className="grid gap-4 p-1 sm:grid-cols-[minmax(0,17rem)_minmax(0,1fr)]">
							<div className="mx-auto flex w-full max-w-64 flex-col gap-2.5 sm:max-w-none">
								<div className="relative aspect-[63/88] overflow-hidden rounded-carta bg-muted">
									{shownFace?.imagen ? (
										<img
											src={searchUrl(shownFace.imagen)}
											alt={shownFace.nombre}
											draggable={false}
											className="size-full object-cover"
										/>
									) : (
										<div className="flex size-full items-center justify-center text-muted-foreground">
											<Icon icon="lucide:image-off" className="size-6" />
										</div>
									)}
								</div>
								{details.dobleCara && (
									<Button size="sm" variant="outline" onClick={() => setFace((c) => 1 - c)}>
										<Icon icon="lucide:repeat-2" />
										{t("See the other face")}
									</Button>
								)}
							</div>
							<div className="flex min-w-0 flex-col gap-4">
								{details.caras.map((c, i) => (
									// A card's faces do not change places.
									<CardFaceDetails key={i} cara={c} />
								))}
								<DetailSection titulo={t("This printing")}>
									<DetailField
										nombre={t("Set")}
										valor={`${details.setNombre} (${details.set.toUpperCase()})`}
									/>
									<DetailField nombre={t("Number")} valor={details.numero} />
									{details.rareza && (
										<DetailField nombre={t("Rarity")} valor={rarityName(details.rareza, t)} />
									)}
									{details.fecha && (
										<DetailField nombre={t("Release date")} valor={details.fecha} />
									)}
									{shownFace?.artista && (
										<DetailField nombre={t("Artist")} valor={shownFace.artista} />
									)}
								</DetailSection>
								<PriceList ficha={details} />
								{details.legalidades.length > 0 && (
									<DetailSection titulo={t("Legality")}>
										<div className="grid grid-cols-2 gap-1">
											{details.legalidades.map((l) => (
												<div
													key={l.formato}
													className="flex min-w-0 items-center justify-between gap-1.5 rounded-md border px-2 py-1"
												>
													<span className="truncate">{FORMATS[l.formato] ?? l.formato}</span>
													<LegalStatus estado={l.estado} />
												</div>
											))}
										</div>
									</DetailSection>
								)}
								{rulings && rulings.length > 0 && (
									<DetailSection titulo={t("Rulings (in English)")}>
										<ul className="flex flex-col gap-2">
											{rulings.map((a) => (
												<li key={`${a.fecha}-${a.texto}`} className="flex flex-col gap-0.5">
													<span className="text-[10px] text-muted-foreground">{a.fecha}</span>
													<span className="whitespace-pre-line">
														<TextWithSymbols texto={a.texto} />
													</span>
												</li>
											))}
										</ul>
									</DetailSection>
								)}
							</div>
							{printings && printings.length > 1 && (
								<div className="flex min-w-0 flex-col gap-1.5 sm:col-span-2">
									<span className="text-[11px] font-semibold text-muted-foreground">
										{t("{n} printings", { n: printings.length })}
									</span>
									<CardGrid
										cartas={printings}
										elegidas={new Set([details.id])}
										onElegir={(c) => open(c.id)}
										columnas="grid-cols-[repeat(3,minmax(0,1fr))] sm:grid-cols-[repeat(auto-fill,minmax(110px,1fr))]"
									/>
								</div>
							)}
						</div>
					)}
				</ScrollRootContext.Provider>
			</DialogCuerpo>
			<DialogFooter className="items-center">
				<div className="flex items-center justify-between gap-2 sm:contents">
					<span className="text-xs">{t("Copies")}</span>
					<NumberField
						valor={copies}
						onChange={(v) => setCopies(Math.max(1, Math.round(v ?? 1)))}
						min={1}
						max={99}
						paso={1}
						ancho="w-16"
					/>
				</div>
				<Button size="sm" onClick={addCards} disabled={!details || adding}>
					{adding ? (
						<Icon icon="lucide:loader-2" className="animate-spin" />
					) : (
						<Icon icon="lucide:plus" />
					)}
					{t("Add to the deck")}
				</Button>
			</DialogFooter>
		</AdaptiveDialog>
	);
}

/**
 * What is written on a face: what is printed in its language or, if there is none, the English
 * Oracle text.
 */
function CardFaceDetails({ cara: c }: { cara: CardDetailsFace }) {
	const text = c.textoImpreso ?? c.texto;
	const pt = c.fuerza !== null && c.resistencia !== null ? `${c.fuerza}/${c.resistencia}` : null;
	return (
		<div className="flex flex-col gap-1.5 text-xs">
			<div className="flex items-start justify-between gap-2.5">
				<span className="min-w-0 text-sm font-semibold">{c.nombreImpreso ?? c.nombre}</span>
				{c.coste && (
					<span className="shrink-0 text-sm">
						<TextWithSymbols texto={c.coste} />
					</span>
				)}
			</div>
			{(c.tipoImpreso ?? c.tipo) && (
				<span className="text-muted-foreground">{c.tipoImpreso ?? c.tipo}</span>
			)}
			{text && (
				<p className="leading-relaxed whitespace-pre-line">
					<TextWithSymbols texto={text} />
				</p>
			)}
			{c.ambientacion && (
				<p className="whitespace-pre-line text-muted-foreground italic">{c.ambientacion}</p>
			)}
			{(pt ?? c.lealtad ?? c.defensa) && (
				<span className="self-end rounded-md border px-1.5 py-0.5 font-semibold tabular-nums">
					{pt ?? c.lealtad ?? c.defensa}
				</span>
			)}
		</div>
	);
}

function PriceList({ ficha: details }: { ficha: CardDetails }) {
	const { t, lang } = useLang();
	const { eur, eurFoil, usd, usdFoil } = details.precios;
	const money = (value: string | null, currency: string) =>
		value === null
			? "—"
			: new Intl.NumberFormat(localeOf(lang), { style: "currency", currency: currency }).format(
					Number(value),
				);
	if (eur === null && eurFoil === null && usd === null && usdFoil === null) return null;
	return (
		<DetailSection titulo={t("Price")}>
			<div className="grid grid-cols-2 gap-x-2.5 gap-y-1">
				<DetailField nombre="EUR" valor={money(eur, "EUR")} />
				<DetailField nombre="EUR foil" valor={money(eurFoil, "EUR")} />
				<DetailField nombre="USD" valor={money(usd, "USD")} />
				<DetailField nombre="USD foil" valor={money(usdFoil, "USD")} />
			</div>
		</DetailSection>
	);
}

function LegalStatus({ estado: state }: { estado: string }) {
	const { t } = useLang();
	const [text, className] =
		state === "legal"
			? [t("Legal"), "text-green-700 dark:text-green-400"]
			: state === "restricted"
				? [t("Restricted"), "text-amber-700 dark:text-amber-400"]
				: state === "banned"
					? [t("Banned"), "text-destructive"]
					: [t("Not legal"), "text-muted-foreground"];
	return <span className={cn("shrink-0 text-[10px] font-medium", className)}>{text}</span>;
}

function rarityName(rarity: string, t: (es: string) => string): string {
	const r = RARITIES.find((x) => x.id === rarity);
	if (r) return t(r.nombre);
	return rarity === "special" ? t("Special") : rarity === "bonus" ? t("Bonus") : rarity;
}

function DetailSection({ titulo: title, children }: { titulo: string; children: React.ReactNode }) {
	return (
		<div className="flex flex-col gap-1.5 text-xs">
			<span className="text-[11px] font-semibold text-muted-foreground">{title}</span>
			{children}
		</div>
	);
}

function DetailField({ nombre: name, valor: value }: { nombre: string; valor: string }) {
	return (
		<div className="flex min-w-0 items-baseline justify-between gap-2.5">
			<span className="shrink-0 text-muted-foreground">{name}</span>
			<span className="min-w-0 truncate text-right">{value}</span>
		</div>
	);
}
