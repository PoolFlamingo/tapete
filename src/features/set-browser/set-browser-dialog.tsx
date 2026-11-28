import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import type { SetInfo } from "@/bindings/SetInfo";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField, type SelectOption } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { SectionBar } from "@/components/section-list";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { loadList } from "@/features/decklist/actions";
import { ScrollRootContext } from "@/features/preview/visibility";
import { CardGrid } from "@/features/variants/card-grid";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { backOnEscape } from "@/lib/mobile-section";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";

/**
 * «Explorar sets» (Fase 8): elegir un set, filtrar por tipo, seleccionar
 * cartas y cargarlas en el deck o llevarlas a la lista.
 */
export function SetBrowserDialog() {
	const isOpen = useUi((s) => s.dialogo?.tipo === "sets");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

/** Las cartas elegidas como líneas de lista con set y número exactos. */
function asList(cards: CardSummary[]): string {
	return cards.map((c) => `1 ${c.name} (${c.set.toUpperCase()}) ${c.collectorNumber}`).join("\n");
}

function Content() {
	const { t, mensaje: message } = useLang();
	const [sets, setSets] = useState<SetInfo[] | null>(null);
	const [setQuery, setSetQuery] = useState("");
	const [set, setSet] = useState<SetInfo | null>(null);
	const [kind, setKind] = useState("all");
	const [cards, setCards] = useState<CardSummary[] | null>(null);
	const [chosen, setChosen] = useState<Set<string>>(new Set());
	const [loading, setLoading] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	// En móvil no caben las dos columnas: primero la lista de sets y, al elegir
	// uno, sus cartas con un botón para volver a la lista.
	const mobile = useFormFactor().tamano === "movil";
	const showCards = !mobile || set !== null;
	const showSets = !mobile || set === null;
	const backToSets = () => {
		setSet(null);
		setCards(null);
		setChosen(new Set());
	};

	useEffect(() => {
		call("sets_list", {})
			.then(setSets)
			.catch((e) => toast.error(message(e)));
	}, [message]);

	useEffect(() => {
		if (!set) return;
		let isCurrent = true;
		setLoading(true);
		setChosen(new Set());
		call("set_cards", { code: set.code, typeFilter: kind === "all" ? null : kind })
			.then((r) => isCurrent && setCards(r))
			.catch((e) => {
				if (!isCurrent) return;
				setCards([]);
				if ((e as { code?: string }).code !== "NotFound") toast.error(message(e));
			})
			.finally(() => isCurrent && setLoading(false));
		return () => {
			isCurrent = false;
		};
	}, [set, kind, message]);

	const visibleList = useMemo(() => {
		const f = setQuery.trim().toLowerCase();
		return (sets ?? []).filter(
			(s) => !f || s.name.toLowerCase().includes(f) || s.code.toLowerCase() === f,
		);
	}, [sets, setQuery]);

	const types: SelectOption<string>[] = [
		{ valor: "all", etiqueta: t("Todos los tipos") },
		{ valor: "creature", etiqueta: t("Criaturas") },
		{ valor: "instant", etiqueta: t("Instantáneos") },
		{ valor: "sorcery", etiqueta: t("Conjuros") },
		{ valor: "artifact", etiqueta: t("Artefactos") },
		{ valor: "enchantment", etiqueta: t("Encantamientos") },
		{ valor: "planeswalker", etiqueta: t("Planeswalkers") },
		{ valor: "land", etiqueta: t("Tierras") },
		{ valor: "token", etiqueta: "Tokens" },
	];

	const selection = (cards ?? []).filter((c) => chosen.has(c.id));
	const close = () => useUi.getState().abrir(null);

	const toList = (replace: boolean) => {
		const text = asList(selection);
		const deck = useDeck.getState();
		const current = deck.deck?.decklistText ?? "";
		deck.setSinHistorial({
			decklistText: replace || !current.trim() ? text : `${current.replace(/\s+$/, "")}\n${text}`,
		});
		useUi.getState().anunciar(t("{n} cartas llevadas a la lista", { n: selection.length }));
		close();
	};

	const load = () => {
		const text = asList(selection);
		close();
		loadList(text, "anadir", t)
			.then((notice) => notice && toast.warning(notice))
			.catch((e) => toast.error(message(e)));
	};

	return (
		<AdaptiveDialog
			className="flex h-[88vh] flex-col sm:max-w-6xl"
			cambiosSinGuardar={false}
			onEscapeKeyDown={backOnEscape(mobile && set !== null, backToSets)}
		>
			<DialogHeader>
				<DialogTitle>{t("Explorar sets")}</DialogTitle>
				<DialogDescription>
					{set
						? `${set.name} · ${set.code.toUpperCase()} · ${set.releasedAt ?? ""}`
						: t("Elige un set de la lista.")}
				</DialogDescription>
			</DialogHeader>
			<div className="flex min-h-0 flex-1 gap-4">
				<div
					className={cn(
						"flex w-full min-w-0 flex-col gap-2 sm:w-64 sm:shrink-0",
						!showSets && "hidden",
					)}
					data-filtro=""
				>
					<div className="relative">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-2 left-2 size-3.5 text-muted-foreground"
						/>
						<Input
							value={setQuery}
							onChange={(e) => setSetQuery(e.target.value)}
							placeholder={t("Buscar set…")}
							className="h-7 pl-7 text-xs"
							type="search"
						/>
					</div>
					<ScrollArea className="min-h-0 flex-1 rounded-md border">
						{!sets ? (
							<div className="flex justify-center py-10">
								<Icon
									icon="lucide:loader-2"
									className="size-4 animate-spin text-muted-foreground"
								/>
							</div>
						) : (
							<div className="flex flex-col p-1">
								{visibleList.map((s) => (
									<button
										key={s.code}
										type="button"
										onClick={() => setSet(s)}
										className={cn(
											"flex items-center gap-2 rounded-sm px-2 py-1 text-left text-xs hover:bg-accent",
											set?.code === s.code && "bg-primary/15 font-medium",
										)}
									>
										<span className="w-10 shrink-0 font-mono text-[10px] text-muted-foreground uppercase">
											{s.code}
										</span>
										<span className="min-w-0 flex-1 truncate">{s.name}</span>
										<span className="text-[10px] text-muted-foreground">{s.cardCount}</span>
									</button>
								))}
							</div>
						)}
					</ScrollArea>
				</div>
				<div className={cn("flex min-w-0 flex-1 flex-col gap-2", !showCards && "hidden")}>
					{mobile && set && <SectionBar titulo={t("Sets")} onVolver={backToSets} />}
					<div className="flex flex-wrap items-center gap-2.5" data-filtro="">
						<SelectField valor={kind} opciones={types} onChange={setKind} ancho="w-44" />
						{cards && cards.length > 0 && (
							<>
								<Button
									size="xs"
									variant="ghost"
									onClick={() => setChosen(new Set(cards.map((c) => c.id)))}
								>
									{t("Elegir todas")}
								</Button>
								<Button
									size="xs"
									variant="ghost"
									onClick={() => setChosen(new Set())}
									disabled={!chosen.size}
								>
									{t("Ninguna")}
								</Button>
							</>
						)}
						{loading && (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin text-muted-foreground" />
						)}
					</div>
					<ScrollArea className="min-h-0 flex-1" onViewportChange={setViewport}>
						<ScrollRootContext.Provider value={viewport}>
							{cards && cards.length === 0 && !loading ? (
								<p className="py-16 text-center text-xs text-muted-foreground">
									{t("Sin resultados.")}
								</p>
							) : (
								<CardGrid
									cartas={cards ?? []}
									elegidas={chosen}
									onElegir={(c) =>
										setChosen((e) => {
											const n = new Set(e);
											if (n.has(c.id)) n.delete(c.id);
											else n.add(c.id);
											return n;
										})
									}
								/>
							)}
						</ScrollRootContext.Provider>
					</ScrollArea>
				</div>
			</div>
			{showCards && (
				<DialogFooter className="items-center">
					<span className="mr-auto text-xs text-muted-foreground">
						{t("{n} elegidas", { n: selection.length })}
					</span>
					<Button
						size="sm"
						variant="outline"
						disabled={!selection.length}
						onClick={() => toList(true)}
					>
						<Icon icon="lucide:replace" />
						{t("Reemplazar lista")}
					</Button>
					<Button
						size="sm"
						variant="outline"
						disabled={!selection.length}
						onClick={() => toList(false)}
					>
						<Icon icon="lucide:list-plus" />
						{t("Añadir a la lista")}
					</Button>
					<Button size="sm" disabled={!selection.length} onClick={load}>
						<Icon icon="lucide:plus" />
						{t("Cargar cartas")}
					</Button>
				</DialogFooter>
			)}
		</AdaptiveDialog>
	);
}
