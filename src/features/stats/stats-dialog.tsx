import { useEffect, useState } from "react";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckStats } from "@/bindings/DeckStats";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { SectionBar, SectionList } from "@/components/section-list";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useLibrary } from "@/features/library/store";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { backOnEscape } from "@/lib/mobile-section";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { LegalityTab } from "./legality";
import { Mana } from "./mana";
import { Overview } from "./overview";
import { PriceList } from "./prices";
import { ProbabilitiesTab } from "./probabilities";
import { RolesTab } from "./roles";
import { type Currency, DECK_KIND_NAMES } from "./texts";
import { TypesTab } from "./types";

type Tab = "resumen" | "mana" | "tipos" | "funciones" | "probabilidades" | "precios" | "legalidad";

/**
 * Estadísticas del deck: las calcula Rust con los datos de Scryfall (de la
 * caché; pide los que falten y refresca precios de más de un día). Aquí solo
 * se pintan, repartidas en pestañas.
 */
export function StatsDialog() {
	const isOpen = useUi((s) => s.dialogo?.tipo === "estadisticas");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

function Content() {
	const { t, mensaje: message } = useLang();
	const cards = useDeck((s) => s.deck?.cards);
	const deckId = useDeck((s) => s.deck?.id ?? null);
	// El formato elegido a mano se guarda con el deck (como en la biblioteca).
	const [kind, setKindState] = useState<DeckKind | null>(null);
	useEffect(() => {
		if (!deckId) return;
		call("deck_kind_get", { id: deckId })
			.then(setKindState)
			.catch(() => {});
	}, [deckId]);
	const setKind = (k: DeckKind | null) => {
		setKindState(k);
		if (deckId)
			call("deck_kind_set", { decks: [deckId], kind: k })
				.then(() => useLibrary.getState().refrescar())
				.catch(() => {});
	};
	const [s, setS] = useState<DeckStats | null>(null);
	const [loading, setLoading] = useState(true);
	const [error, setError] = useState<unknown>(null);
	const [tab, setTab] = useState<Tab>("resumen");
	// En móvil las pestañas son una lista que entra en cada sección (`null` = la lista).
	const { tamano: size, horizontal } = useFormFactor();
	const mobile = size === "movil";
	const [entered, setEntered] = useState<Tab | null>(null);
	const inSection = mobile && entered !== null;
	// De lado, la barra de la sección comparte fila con el selector: cada fila cuenta.
	const inlineSection = inSection && horizontal;
	const [currency, setCurrency] = useState<Currency>("eur");
	const [attempt, setAttempt] = useState(0);

	useEffect(() => {
		if (!cards) return;
		let isCurrent = true;
		setLoading(true);
		setError(null);
		call("deck_stats", { cards: cards, kind })
			.then((r) => isCurrent && setS(r))
			.catch((e) => isCurrent && setError(e))
			.finally(() => isCurrent && setLoading(false));
		return () => {
			isCurrent = false;
		};
	}, [cards, kind, attempt]);

	const tabs: { valor: Tab; texto: string; icono: string }[] = [
		{ valor: "resumen", texto: t("Resumen"), icono: "lucide:layout-dashboard" },
		{ valor: "mana", texto: t("Maná"), icono: "lucide:droplet" },
		{ valor: "tipos", texto: t("Tipos"), icono: "lucide:shapes" },
		{ valor: "funciones", texto: t("Funciones"), icono: "lucide:wrench" },
		{ valor: "probabilidades", texto: t("Probabilidades"), icono: "lucide:dices" },
		{ valor: "precios", texto: t("Precios"), icono: "lucide:coins" },
		{ valor: "legalidad", texto: t("Legalidad"), icono: "lucide:scale" },
	];

	return (
		<AdaptiveDialog
			className="flex h-[88vh] flex-col sm:max-w-5xl [&_button[data-slot=tooltip-trigger]]:text-xs"
			cambiosSinGuardar={false}
			onEscapeKeyDown={backOnEscape(inSection, () => setEntered(null))}
		>
			<DialogHeader className="pr-6">
				<DialogTitle className="flex items-center gap-2">
					{t("Estadísticas del deck")}
					{loading && s && (
						<Icon icon="lucide:loader-2" className="size-4 animate-spin text-muted-foreground" />
					)}
				</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"Datos y precios de Scryfall. Las cartas propias cuentan si están vinculadas a su carta de Scryfall.",
					)}
				</DialogDescription>
			</DialogHeader>
			{error !== null ? (
				<div className="flex flex-col items-center gap-2.5 py-10 text-xs">
					<p className="text-center text-destructive">{message(error)}</p>
					<Button size="sm" variant="outline" onClick={() => setAttempt((n) => n + 1)}>
						<Icon icon="lucide:refresh-cw" className="size-4" />
						{t("Reintentar")}
					</Button>
				</div>
			) : !s ? (
				<div className="flex flex-1 flex-col items-center justify-center gap-2 text-xs text-muted-foreground">
					<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
					{t("Leyendo los datos de las cartas…")}
				</div>
			) : (
				<Tabs value={tab} onValueChange={(v) => setTab(v as Tab)} className="min-h-0 flex-1">
					<div className="flex flex-wrap items-center justify-between gap-2">
						{!mobile && (
							<TabsList>
								{tabs.map((p) => (
									<TabsTrigger key={p.valor} value={p.valor}>
										{p.texto}
									</TabsTrigger>
								))}
							</TabsList>
						)}
						{inlineSection && (
							<div className="min-w-0 flex-1">
								<SectionBar
									titulo={tabs.find((p) => p.valor === entered)?.texto ?? ""}
									onVolver={() => setEntered(null)}
								/>
							</div>
						)}
						<div className="flex w-full items-center gap-1.5 sm:w-auto">
							<Select
								value={kind ?? "auto"}
								onValueChange={(v) => setKind(v === "auto" ? null : (v as DeckKind))}
							>
								<SelectTrigger
									size="sm"
									className="h-7 min-w-0 flex-1 text-xs sm:w-60 sm:flex-none"
								>
									<SelectValue />
								</SelectTrigger>
								<SelectContent>
									<SelectItem value="auto" className="text-xs">
										{t("Automático: {c}", {
											c: t(DECK_KIND_NAMES[s.detectedKind] ?? s.detectedKind),
										})}
									</SelectItem>
									{(["commander", "constructed", "limited"] as const).map((k) => (
										<SelectItem key={k} value={k} className="text-xs">
											{t(DECK_KIND_NAMES[k])}
										</SelectItem>
									))}
								</SelectContent>
							</Select>
							<ToggleGroup
								type="single"
								variant="outline"
								size="sm"
								value={currency}
								onValueChange={(v) => v && setCurrency(v as Currency)}
							>
								<ToggleGroupItem value="eur" className="h-7 px-2 text-[11px]">
									€
								</ToggleGroupItem>
								<ToggleGroupItem value="usd" className="h-7 px-2 text-[11px]">
									$
								</ToggleGroupItem>
							</ToggleGroup>
						</div>
					</div>
					<DialogCuerpo>
						{mobile && entered === null && (
							<SectionList
								secciones={tabs.map((p) => ({ id: p.valor, titulo: p.texto, icono: p.icono }))}
								onElegir={(id) => {
									setTab(id as Tab);
									setEntered(id as Tab);
								}}
							/>
						)}
						{inSection && !inlineSection && (
							<div className="pb-2.5">
								<SectionBar
									titulo={tabs.find((p) => p.valor === entered)?.texto ?? ""}
									onVolver={() => setEntered(null)}
								/>
							</div>
						)}
						{!(mobile && entered === null) && (
							<>
								<TabsContent value="resumen">
									<Overview s={s} moneda={currency} />
								</TabsContent>
								<TabsContent value="mana">
									<Mana s={s} />
								</TabsContent>
								<TabsContent value="tipos">
									<TypesTab s={s} />
								</TabsContent>
								<TabsContent value="funciones">
									<RolesTab s={s} />
								</TabsContent>
								<TabsContent value="probabilidades">
									<ProbabilitiesTab s={s} />
								</TabsContent>
								<TabsContent value="precios">
									<PriceList s={s} moneda={currency} />
								</TabsContent>
								<TabsContent value="legalidad">
									<LegalityTab s={s} />
								</TabsContent>
							</>
						)}
					</DialogCuerpo>
				</Tabs>
			)}
		</AdaptiveDialog>
	);
}
