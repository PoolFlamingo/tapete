import { useEffect, useRef, useState } from "react";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckStats } from "@/bindings/DeckStats";
import type { GameList } from "@/bindings/GameList";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { SectionBar, SectionList } from "@/components/section-list";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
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
import { useLibrary } from "@/features/library/store";
import { useGameLists } from "@/features/table/lists/store";
import { useFormFactor } from "@/lib/form-factor";
import { call, on } from "@/lib/ipc";
import { backOnEscape } from "@/lib/mobile-section";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { BracketTab } from "./bracket/bracket-tab";
import { useCurrency, usePriceBasis } from "./currency";
import { CurrencyToggle } from "./currency-toggle";
import { LegalityTab } from "./legality";
import { Mana } from "./mana";
import { Overview } from "./overview";
import { PriceList } from "./prices";
import { ProbabilitiesTab } from "./probabilities";
import { RolesTab } from "./roles";
import { DECK_KIND_NAMES } from "./texts";
import { TypesTab } from "./types";
import { usePricesArriving } from "./use-prices-arriving";

type Tab = "summary" | "bracket" | "mana" | "types" | "roles" | "odds" | "prices" | "legality";

/** The value of the list selector that means the whole deck. */
const WHOLE = "whole";

/**
 * Deck statistics: Rust computes them with the Scryfall data (from the cache; it requests what is
 * missing and refreshes prices older than a day). Here they are only painted, split into tabs.
 * They are of the whole deck or of one of its game lists.
 */
export function StatsDialog() {
	const isOpen = useUi((s) => s.dialog?.kind === "stats");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

function Content() {
	const { t, message } = useLang();
	const cards = useDeck((s) => s.deck?.cards);
	const deckId = useDeck((s) => s.deck?.id ?? null);
	// The format chosen by hand is saved with the deck (as in the library).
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
				.then(() => useLibrary.getState().refresh())
				.catch(() => {});
	};
	// The list being looked at: the whole deck each time the statistics are opened.
	const [lists, setLists] = useState<GameList[]>([]);
	const [listId, setListId] = useState(WHOLE);
	const listsVersion = useGameLists((g) => g.version);
	useEffect(() => {
		void listsVersion;
		if (!deckId) return;
		let isCurrent = true;
		call("table_lists", { deck: deckId })
			.then((r) => isCurrent && setLists(r.lists))
			.catch(() => isCurrent && setLists([]));
		return () => {
			isCurrent = false;
		};
	}, [deckId, listsVersion]);
	const list = lists.find((l) => l.id === listId) ?? null;
	const [s, setS] = useState<DeckStats | null>(null);
	const [loading, setLoading] = useState(true);
	const [error, setError] = useState<unknown>(null);
	const [tab, setTab] = useState<Tab>("summary");
	// On mobile the tabs are a list that goes into each section (`null` = the list).
	const { size, horizontal } = useFormFactor();
	const mobile = size === "phone";
	const [entered, setEntered] = useState<Tab | null>(null);
	const inSection = mobile && entered !== null;
	// In landscape, the section bar shares a row with the selector: every row counts.
	const inlineSection = inSection && horizontal;
	const currency = useCurrency((c) => c.currency);
	const basis = usePriceBasis((c) => c.basis);
	const [attempt, setAttempt] = useState(0);
	// The next count asks for every price again («Update prices»).
	const refreshNext = useRef(false);
	// The next count looks for the combos again («Look for the combos again»).
	const combosNext = useRef(false);
	const combosPending = useRef(false);

	useEffect(() => {
		if (!cards) return;
		let isCurrent = true;
		setLoading(true);
		setError(null);
		const refresh = refreshNext.current;
		refreshNext.current = false;
		const combos = { deck: deckId, refresh: combosNext.current };
		combosNext.current = false;
		call("deck_stats", { cards: cards, kind, list, prices: { basis, currency, refresh }, combos })
			.then((r) => isCurrent && setS(r))
			.catch((e) => isCurrent && setError(e))
			.finally(() => isCurrent && setLoading(false));
		return () => {
			isCurrent = false;
		};
	}, [cards, kind, list, basis, currency, attempt, deckId]);
	// The prices still coming from Scryfall in the background: counted again as they arrive.
	usePricesArriving(s?.prices.pending ?? 0, () => setAttempt((n) => n + 1));
	// The lists behind the brackets are renewed once a week, in the background.
	useEffect(() => {
		const again = () => setAttempt((n) => n + 1);
		// And the combos arrive when they are got: those of other decks (the library's) change nothing.
		const stops = [
			on("brackets://updated", again),
			on("combos://updated", () => combosPending.current && again()),
		];
		return () => {
			for (const stop of stops) void stop.then((f) => f());
		};
	}, []);

	const bracket = s?.bracket ?? null;
	combosPending.current = bracket?.combosPending ?? false;
	// The bracket is only Commander's: in another format its tab is not there.
	const only = (x: Tab) => (x === "bracket" && !bracket ? "summary" : x);
	const tabs: { value: Tab; text: string; icon: string }[] = [
		{ value: "summary", text: t("Overview"), icon: "lucide:layout-dashboard" },
		...(bracket
			? [{ value: "bracket" as const, text: t("Bracket"), icon: "game-icons:laurel-crown" }]
			: []),
		{ value: "mana", text: t("Mana"), icon: "lucide:droplet" },
		{ value: "types", text: t("Types"), icon: "lucide:shapes" },
		{ value: "roles", text: t("Roles"), icon: "lucide:wrench" },
		{ value: "odds", text: t("Probabilities"), icon: "lucide:dices" },
		{ value: "prices", text: t("Prices"), icon: "lucide:coins" },
		{ value: "legality", text: t("Legality"), icon: "lucide:scale" },
	];

	return (
		<AdaptiveDialog
			className="flex h-[88vh] flex-col sm:max-w-5xl [&_button[data-slot=tooltip-trigger]]:text-xs"
			unsavedChanges={false}
			onEscapeKeyDown={backOnEscape(inSection, () => setEntered(null))}
		>
			<DialogHeader className="pr-6">
				<DialogTitle className="flex items-center gap-2">
					{t("Deck stats")}
					{loading && s && (
						<Icon icon="lucide:loader-2" className="size-4 animate-spin text-muted-foreground" />
					)}
				</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"Data and prices from Scryfall. Custom cards count if they're linked to their Scryfall card or you have written their data.",
					)}
				</DialogDescription>
			</DialogHeader>
			{error !== null ? (
				<div className="flex flex-col items-center gap-2.5 py-10 text-xs">
					<p className="text-center text-destructive">{message(error)}</p>
					<Button size="sm" variant="outline" onClick={() => setAttempt((n) => n + 1)}>
						<Icon icon="lucide:refresh-cw" className="size-4" />
						{t("Retry")}
					</Button>
				</div>
			) : !s ? (
				<div className="flex flex-1 flex-col items-center justify-center gap-2 text-xs text-muted-foreground">
					<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
					{t("Reading card data…")}
				</div>
			) : (
				<Tabs value={only(tab)} onValueChange={(v) => setTab(v as Tab)} className="min-h-0 flex-1">
					<div className="flex flex-wrap items-center justify-between gap-2">
						{!mobile && (
							<TabsList>
								{tabs.map((p) => (
									<TabsTrigger key={p.value} value={p.value}>
										{p.text}
									</TabsTrigger>
								))}
							</TabsList>
						)}
						{inlineSection && (
							<div className="min-w-0 flex-1">
								<SectionBar
									title={tabs.find((p) => entered && p.value === only(entered))?.text ?? ""}
									onBack={() => setEntered(null)}
								/>
							</div>
						)}
						<div className="flex w-full flex-wrap items-center gap-1.5 sm:ml-auto sm:w-auto sm:flex-nowrap">
							{lists.length > 0 && (
								<Select value={list?.id ?? WHOLE} onValueChange={setListId}>
									<SelectTrigger
										size="sm"
										className="h-7 w-full min-w-0 text-xs sm:w-44"
										aria-label={t("Which cards the statistics count")}
									>
										<SelectValue />
									</SelectTrigger>
									<SelectContent>
										<SelectItem value={WHOLE} className="text-xs">
											{t("Whole deck##stats")}
										</SelectItem>
										{lists.map((l) => (
											<SelectItem key={l.id} value={l.id} className="text-xs">
												{l.name}
											</SelectItem>
										))}
									</SelectContent>
								</Select>
							)}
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
										{t("Automatic: {c}", {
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
							<CurrencyToggle />
						</div>
					</div>
					<DialogBody>
						{mobile && entered === null && (
							<SectionList
								sections={tabs.map((p) => ({ id: p.value, title: p.text, icon: p.icon }))}
								onPick={(id) => {
									setTab(id as Tab);
									setEntered(id as Tab);
								}}
							/>
						)}
						{inSection && !inlineSection && (
							<div className="pb-2.5">
								<SectionBar
									title={tabs.find((p) => entered && p.value === only(entered))?.text ?? ""}
									onBack={() => setEntered(null)}
								/>
							</div>
						)}
						{!(mobile && entered === null) && (
							<>
								<TabsContent value="summary">
									<Overview
										s={s}
										coin={currency}
										onBracket={() => {
											setTab("bracket");
											if (mobile) setEntered("bracket");
										}}
									/>
								</TabsContent>
								{bracket && cards && (
									<TabsContent value="bracket">
										<BracketTab
											s={s}
											b={bracket}
											cards={cards}
											list={list}
											deckId={deckId}
											onAgain={(refresh) => {
												combosNext.current = refresh;
												setAttempt((n) => n + 1);
											}}
										/>
									</TabsContent>
								)}
								<TabsContent value="mana">
									<Mana s={s} />
								</TabsContent>
								<TabsContent value="types">
									<TypesTab s={s} />
								</TabsContent>
								<TabsContent value="roles">
									<RolesTab s={s} />
								</TabsContent>
								<TabsContent value="odds">
									<ProbabilitiesTab s={s} />
								</TabsContent>
								<TabsContent value="prices">
									<PriceList
										prices={s.prices}
										copies={s.cards}
										coin={currency}
										onRefresh={() => {
											refreshNext.current = true;
											setAttempt((n) => n + 1);
										}}
									/>
								</TabsContent>
								<TabsContent value="legality">
									<LegalityTab s={s} />
								</TabsContent>
							</>
						)}
					</DialogBody>
				</Tabs>
			)}
		</AdaptiveDialog>
	);
}
