import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import type { ListCard } from "@/bindings/ListCard";
import type { ListWarning } from "@/bindings/ListWarning";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuButton, MenuRow, MenuSheet } from "@/components/menu-sheet";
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
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { COVER_WIDTH } from "@/features/library/grid-view";
import { useFormFactor } from "@/lib/form-factor";
import { thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { useMobileTable } from "../table-format";
import {
	blocksStart,
	countCards,
	defaultChoice,
	type ListChoice,
	toggleCard,
	toggleCommander,
	withCopies,
} from "./choice";
import { ListPricesDialog, useListTotal } from "./list-prices-dialog";
import { useListPrices } from "./use-list-prices";

type T = (source: string, vars?: Record<string, string | number>) => string;

/** A warning from the check, in words. */
export function warningText(a: ListWarning, t: T): string {
	switch (a.type) {
		case "size":
			return a.until === null
				? t("It has {n} cards and the format requires at least {min}.", {
						n: a.has,
						min: a.fromSide,
					})
				: a.until === a.fromSide
					? t("It has {n} cards and the format requires {min}.", { n: a.has, min: a.fromSide })
					: t("It has {n} cards and the format requires {min} to {max}.", {
							n: a.has,
							min: a.fromSide,
							max: a.until,
						});
		case "noCommander":
			return t("The commander is missing.");
		case "tooManyCommanders":
			return t("The official rules allow at most two commanders: agree on it with your table.");
		case "cannotBeCommander":
			return t("{card} can't be a commander.", { card: a.name });
		case "noPartner":
			return t("Two commanders only with Partner or a Background.");
		case "duplicate":
			return t(
				"{card} appears {times} times. If they are copies that act as tokens, mark them in the deck (right click › Mark › Copy).",
				{ card: a.name, times: a.times },
			);
		case "outsideColorIdentity":
			return t("{card} is outside the commander's color identity.", { card: a.name });
		case "noLongerThere":
			return t("{n} cards in the list are no longer in the deck.", { n: a.n });
	}
}

const MARKS: Record<string, string> = {
	variant: "Variant",
	optional: "Optional",
	sideboard: "Sideboard",
};

/**
 * **Game list editor**: from a deck with more cards than are played, the
 * commander (a specific copy: whichever design variant you want) and the others.
 * The deck does not change. Rust checks the list on every change and the
 * warnings appear below; it can be saved half done, but a list with red warnings
 * does not let the game start.
 *
 * On a phone the cards come first: "Commander" and "Cards" are full-height tabs,
 * the rest stays in loose rows (sideways, in a column on the left) and the
 * warnings in a sheet.
 */
export function GameListDialog({
	isOpen,
	onClose,
	deckId,
	format,
	list,
	onSaved,
	onRemoved: onDeleted,
}: {
	isOpen: boolean;
	onClose: () => void;
	deckId: string;
	format: Format;
	/** The one being edited, or `null` for a new one. */
	list: GameList | null;
	onSaved: (l: GameList) => void;
	onRemoved: (id: string) => void;
}) {
	const { t, message: errorMessage } = useLang();
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	const side = mobile && horizontal;
	/** With the option of the game on, also the cards that were not found (`unidentified-switch.tsx`).
	 *  An experimental deck shows its experimental ones without it: Rust decides (`in_the_editor`). */
	const unidentified = useUi((x) => x.table.unidentified);
	const [tab, setTab] = useState<"commander" | "cards">("cards");
	const [showWarnings, setShowWarnings] = useState(false);
	const [all, setAll] = useState<ListCard[] | null>(null);
	const [name, setName] = useState("");
	const [choice, setChoice] = useState<ListChoice>({ commanders: [], cards: [] });
	const [warnings, setWarnings] = useState<ListWarning[]>([]);
	const [filter, setFilter] = useState("");
	const [onlyChosen, setOnlyChosen] = useState(false);
	const [saving, setSaving] = useState(false);
	// Whoever opens may pass a new function on each paint: do not let it reread.
	const close = useRef(onClose);
	close.current = onClose;
	// What there was on opening, to know whether there are unsaved changes.
	const atOpen = useRef("");
	const commander = format === "commander";
	const singleton = commander;

	// The deck's cards, on opening.
	useEffect(() => {
		if (!isOpen) return;
		let alive = true;
		setAll(null);
		call("table_list_cards", { deck: deckId, unidentified })
			.then((c) => {
				if (!alive) return;
				const initial = list
					? { commanders: list.commanders, cards: list.cards }
					: defaultChoice(c);
				atOpen.current = JSON.stringify([list?.name ?? "", initial]);
				setAll(c);
				setName(list?.name ?? "");
				setChoice(initial);
				setTab(initial.commanders.length === 0 ? "commander" : "cards");
			})
			.catch((e) => {
				toast.error(errorMessage(e));
				close.current();
			});
		return () => {
			alive = false;
		};
	}, [isOpen, deckId, list, errorMessage, unidentified]);

	// Rust's check, a little after each change.
	useEffect(() => {
		if (!isOpen || !all) return;
		const id = window.setTimeout(() => {
			call("table_list_check", {
				deck: deckId,
				format: format,
				list: { id: list?.id ?? "", name: name, ...choice },
				unidentified,
			})
				.then(setWarnings)
				.catch(() => setWarnings([]));
		}, 250);
		return () => window.clearTimeout(id);
	}, [isOpen, all, deckId, format, choice, list?.id, name, unidentified]);

	const groups = useMemo(() => {
		const f = filter.trim().toLowerCase();
		const picked = new Set([...choice.commanders, ...choice.cards]);
		const m = new Map<string, ListCard[]>();
		for (const c of all ?? []) {
			if (f && !c.name.toLowerCase().includes(f) && !(c.kind ?? "").toLowerCase().includes(f))
				continue;
			if (onlyChosen && !picked.has(c.id)) continue;
			m.set(c.name, [...(m.get(c.name) ?? []), c]);
		}
		return [...m.entries()].sort(([a], [b]) => a.localeCompare(b));
	}, [all, filter, onlyChosen, choice]);

	const candidates = useMemo(() => {
		const f = mobile ? filter.trim().toLowerCase() : "";
		return (all ?? []).filter(
			(c) =>
				c.canBeCommander &&
				(!f || c.name.toLowerCase().includes(f) || (c.kind ?? "").toLowerCase().includes(f)),
		);
	}, [all, filter, mobile]);
	const n = countCards(choice);
	// The price of what is chosen right now, saved or not.
	const priced = useMemo(() => (all ? [{ id: "", name: "", ...choice }] : null), [all, choice]);
	const {
		prices,
		error: priceError,
		refresh: refreshPrices,
	} = useListPrices(deckId, isOpen ? priced : null, 250);
	const listPrices = prices?.get("") ?? null;
	const total = useListTotal(listPrices);
	const [showPrices, setShowPrices] = useState(false);
	const requiredCount = commander ? 100 : null;
	const blocked = warnings.some(blocksStart);
	/** It has cards that the game leaves out unless it allows them: said here, not when starting. */
	const asksToAllow = useMemo(() => {
		if (unidentified) return false;
		const picked = new Set([...choice.commanders, ...choice.cards]);
		return (all ?? []).some((c) => c.experimental && picked.has(c.id));
	}, [all, choice, unidentified]);
	const unsaved = all !== null && JSON.stringify([name, choice]) !== atOpen.current;
	useCloseGuardState({ inProgress: saving, unsaved: unsaved });

	const save = async () => {
		setSaving(true);
		try {
			const l = await call("table_list_save", {
				deck: deckId,
				list: { id: list?.id ?? "", name: name, ...choice },
			});
			onSaved(l);
			onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setSaving(false);
		}
	};
	const toDelete = async () => {
		if (!list) return;
		try {
			await call("table_list_delete", { deck: deckId, id: list.id });
			onDeleted(list.id);
			onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		}
	};

	// On mobile, three per row and at higher resolution: they must be recognizable.
	const cardWidth = mobile ? 92 : 75;
	const thumbnail = (c: ListCard, chosen: boolean, onPress: () => void, crown = false) => (
		<button
			key={c.id}
			type="button"
			onClick={onPress}
			className={cn(
				"group/copy relative shrink-0 overflow-hidden rounded-card bg-muted transition-shadow",
				mobile ? "h-[129px] w-[92px]" : "h-[105px] w-[75px]",
				chosen && "ring-2 ring-primary",
			)}
			aria-pressed={chosen}
			aria-label={c.name}
		>
			{c.image ? (
				<img
					src={thumbnailUrl(c.image, COVER_WIDTH, mobile ? 244 : 146)}
					alt=""
					loading="lazy"
					className="size-full object-cover"
					draggable={false}
				/>
			) : (
				<span className="flex size-full items-center p-1 text-center text-[9px]">{c.name}</span>
			)}
			{chosen && (
				<span className="absolute top-0.5 right-0.5 rounded-full bg-primary p-0.5 text-primary-foreground">
					{crown ? (
						<Icon icon="game-icons:crown" className="size-2.5" />
					) : (
						<Icon icon="lucide:check" className="size-2.5" />
					)}
				</span>
			)}
			{c.experimental && (
				<span className="absolute top-0.5 left-0.5 rounded-full bg-black/70 p-0.5 text-white">
					<Icon icon="game-icons:erlenmeyer" className="size-2.5" />
				</span>
			)}
			{c.mark && MARKS[c.mark] && (
				<span className="absolute inset-x-0 bottom-0 bg-violet-600/85 text-center text-[8px] text-white">
					{t(MARKS[c.mark])}
				</span>
			)}
			{/* 🛑 What is not chosen is dimmed with a veil of the dialog's colour, never with `opacity`: while
			    an opacity is animated WebKitGTK moves the card to a layer of its own and rounds again the ones
			    below (the cells measure fractions of a pixel), and the whole column jumped on pointing at one. */}
			<span
				aria-hidden="true"
				className={cn(
					"pointer-events-none absolute inset-0 transition-colors",
					chosen ? "bg-card/0" : "bg-card/55 group-hover/copy:bg-card/20",
				)}
			/>
		</button>
	);

	// A grid of cells of the same size (the card and its name underneath): a card's variants
	// and the basics with their counter no longer mess up the rows.
	const gridStyle = { gridTemplateColumns: `repeat(auto-fill, ${cardWidth}px)` };
	const cell = (
		c: ListCard,
		chosen: boolean,
		onPress: () => void,
		crown = false,
		counter?: React.ReactNode,
	) => (
		<div key={c.id} className="flex flex-col items-center gap-1" style={{ width: cardWidth }}>
			{thumbnail(c, chosen, onPress, crown)}
			<span className="w-full truncate text-center text-[10px]">{c.name}</span>
			{counter}
		</div>
	);

	const commanderGrid = (
		<div className="grid content-start justify-center gap-x-1.5 gap-y-2 p-1" style={gridStyle}>
			{candidates.length === 0 && (
				<p className="col-span-full text-[11px] text-muted-foreground">
					{t("No card in the deck can be a commander.")}
				</p>
			)}
			{candidates.map((c) =>
				cell(
					c,
					choice.commanders.includes(c.id),
					() => setChoice((e) => toggleCommander(e, c, all ?? [])),
					true,
				),
			)}
		</div>
	);
	const cardGrid = (
		<div className="grid content-start justify-center gap-x-2.5 gap-y-2 p-2" style={gridStyle}>
			{groups.flatMap(([cardName, copies]) => {
				const picked = copies.filter(
					(c) => choice.cards.includes(c.id) || choice.commanders.includes(c.id),
				).length;
				const first = copies[0];
				// The basics (no limit): one cell with how many.
				if (first?.unlimited && copies.length > 1)
					return [
						cell(
							first,
							picked > 0,
							() => setChoice((e) => withCopies(e, copies, picked > 0 ? 0 : copies.length)),
							false,
							// With a finger the buttons are bigger: the number goes above them, or they would
							// step on the ones of the next card.
							<div
								key={`${cardName}-n`}
								className="flex items-center gap-1 text-[11px] [[data-touch]_&]:w-full [[data-touch]_&]:flex-wrap [[data-touch]_&]:justify-between"
							>
								<Button
									size="icon"
									variant="outline"
									className="size-5"
									aria-label={t("One fewer")}
									onClick={() => setChoice((e) => withCopies(e, copies, picked - 1))}
								>
									−
								</Button>
								<span className="min-w-8 text-center tabular-nums [[data-touch]_&]:order-first [[data-touch]_&]:w-full">
									{picked}/{copies.length}
								</span>
								<Button
									size="icon"
									variant="outline"
									className="size-5"
									aria-label={t("One more")}
									onClick={() => setChoice((e) => withCopies(e, copies, picked + 1))}
								>
									+
								</Button>
							</div>,
						),
					];
				return copies.map((c) =>
					cell(
						c,
						choice.cards.includes(c.id) || choice.commanders.includes(c.id),
						() => setChoice((e) => toggleCard(e, c, all ?? [], singleton)),
						choice.commanders.includes(c.id),
					),
				);
			})}
			{groups.length === 0 && (
				<p className="col-span-full p-4 text-xs text-muted-foreground">{t("No card matches.")}</p>
			)}
		</div>
	);
	const warningList = (
		<ul className="flex flex-col gap-0.5 p-1 text-xs">
			{warnings.map((a, i) => (
				<li
					key={`${a.type}-${i}`}
					className={cn(
						"flex items-center gap-1.5",
						blocksStart(a) ? "text-destructive" : "text-amber-600 dark:text-amber-400",
					)}
				>
					<Icon icon="lucide:alert-triangle" className="size-3.5 shrink-0" />
					{warningText(a, t)}
				</li>
			))}
		</ul>
	);
	const tally = (
		<span
			className={cn(
				"shrink-0 rounded-full px-2 py-0.5 text-xs font-semibold tabular-nums",
				requiredCount !== null && n !== requiredCount
					? "bg-amber-500/20 text-amber-600 dark:text-amber-300"
					: "bg-primary/15 text-primary",
			)}
		>
			{requiredCount !== null ? `${n} / ${requiredCount}` : t("{n} cards", { n })}
		</span>
	);
	const priceButton = (
		<Button
			variant="outline"
			size="sm"
			className="shrink-0 gap-1.5 tabular-nums"
			aria-label={total ? `${t("Price breakdown")}: ${total}` : t("Price breakdown")}
			onClick={() => setShowPrices(true)}
		>
			{!(mobile && !side) && <Icon icon="lucide:coins" className="size-3.5" />}
			{total ?? "…"}
		</Button>
	);
	const priceDialog = (
		<ListPricesDialog
			isOpen={showPrices}
			onClose={() => setShowPrices(false)}
			name={name}
			prices={listPrices}
			error={priceError}
			onRefresh={refreshPrices}
		/>
	);
	const blockingText = t("You can save it unfinished, but then it won't let you start the game.");
	// Without a name it cannot be saved: it is said in warning colour next to the field, instead of
	// leaving “Save” off with no explanation.
	const unnamed = all !== null && !name.trim();
	const unnamedWarning = unnamed && (
		<span className="flex min-w-0 items-center gap-1.5 text-xs text-amber-600 dark:text-amber-400">
			<Icon icon="lucide:alert-triangle" className="size-3.5 shrink-0" />
			<span className="min-w-0">{t("The list needs a name to be saved.")}</span>
		</span>
	);
	const unnamedField = unnamed && "border-amber-500/70 focus-visible:border-amber-500";
	const saveButton = (
		<Button
			className={cn(mobile && "min-w-0 flex-1")}
			onClick={() => void save()}
			disabled={!all || !name.trim() || saving}
		>
			{saving ? (
				<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
			) : (
				<Icon icon="lucide:check" className="size-4" />
			)}
			{t("Save")}
		</Button>
	);
	const cancelButton = (
		<Button
			variant="outline"
			className={cn(mobile && "min-w-0 flex-1")}
			onClick={onClose}
			disabled={saving}
		>
			{t("Cancel")}
		</Button>
	);
	const header = (
		<DialogHeader>
			<DialogTitle>{list ? t("Edit game list") : t("New game list")}</DialogTitle>
			<DialogDescription className={cn(mobile && "sr-only")}>
				{commander
					? t(
							"Choose the commander (whichever variant you like) and 99 more cards. The deck doesn't change.",
						)
					: t("Choose the cards you play with. The deck doesn't change.")}
			</DialogDescription>
		</DialogHeader>
	);
	const reading = (
		<div className="flex flex-1 items-center justify-center gap-2 text-xs text-muted-foreground">
			<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
			{t("Reading the deck's cards…")}
		</div>
	);

	// ── Mobile
	if (mobile) {
		// Sideways with the keyboard about 120 dp remain: only the fields and the cards.
		const hiddenWithKeyboard = "landscape:[[data-keyboard]_&]:hidden";
		const footer = (
			<DialogFooter className={cn("!flex-row items-center gap-1.5", hiddenWithKeyboard)}>
				{list && (
					<Button
						size="icon"
						variant="outline"
						className="shrink-0"
						aria-label={t("Delete")}
						onClick={() => void toDelete()}
						disabled={saving}
					>
						<Icon icon="lucide:trash-2" className="size-4" />
					</Button>
				)}
				{cancelButton}
				{saveButton}
			</DialogFooter>
		);
		const warningsButton = warnings.length > 0 && (
			<Button
				variant="outline"
				className={cn(
					"w-full shrink-0",
					hiddenWithKeyboard,
					blocked ? "text-destructive" : "text-amber-600 dark:text-amber-400",
				)}
				onClick={() => setShowWarnings(true)}
			>
				<Icon icon="lucide:alert-triangle" className="size-4" />
				{t("Warnings")} ({warnings.length})
			</Button>
		);
		const controls = all && (
			<>
				<Input
					value={name}
					onChange={(e) => setName(e.target.value)}
					placeholder={t("List name")}
					aria-label={t("List name")}
					maxLength={60}
					className={cn("h-10 w-full shrink-0 text-sm", unnamedField)}
				/>
				{unnamedWarning}
				<div className="flex shrink-0 items-center gap-1">
					<div className="relative min-w-0 flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={filter}
							onChange={(e) => setFilter(e.target.value)}
							placeholder={t("Name or type…")}
							className="h-10 pl-8 text-sm"
						/>
					</div>
					<Button
						size="icon-sm"
						variant={onlyChosen ? "secondary" : "ghost"}
						aria-label={t("Chosen only")}
						aria-pressed={onlyChosen}
						onClick={() => setOnlyChosen((v) => !v)}
					>
						<Icon icon="lucide:list-checks" />
					</Button>
					<MenuButton label={t("More actions")} title={t("Game list")}>
						<MenuRow
							icon="lucide:list-restart"
							text={t("As in the deck")}
							onClick={() => setChoice(defaultChoice(all))}
						/>
						<MenuRow
							icon="lucide:eraser"
							text={t("None##feminine")}
							onClick={() => setChoice({ commanders: [], cards: [] })}
						/>
					</MenuButton>
				</div>
			</>
		);
		const cardsArea = all ? (
			<div className="flex min-h-0 min-w-0 flex-1 flex-col gap-1.5">
				{/* Sideways, this row is that of the close X. */}
				<div
					className={cn(
						"flex shrink-0 items-center gap-1.5",
						side && "min-h-10 pr-10",
						hiddenWithKeyboard,
					)}
				>
					{commander && (
						<ToggleGroup
							type="single"
							variant="outline"
							value={tab}
							onValueChange={(v) => (v === "commander" || v === "cards") && setTab(v)}
							className="min-w-0 flex-1"
						>
							{/* Each one as wide as its name: upright on a phone they share the row with the price. */}
							<ToggleGroupItem value="commander" className="min-w-0 flex-auto gap-1 px-1.5 text-xs">
								<Icon icon="game-icons:crown" className="size-3.5" />
								<span className="truncate">{t("Commander##card")}</span>
							</ToggleGroupItem>
							<ToggleGroupItem value="cards" className="min-w-0 flex-auto px-1.5 text-xs">
								<span className="truncate">{t("Cards")}</span>
							</ToggleGroupItem>
						</ToggleGroup>
					)}
					<span className={cn(!commander && "ml-auto")}>{tally}</span>
					{priceButton}
				</div>
				<ScrollArea className="min-h-0 flex-1 rounded-lg border">
					{commander && tab === "commander" ? commanderGrid : cardGrid}
				</ScrollArea>
			</div>
		) : (
			reading
		);
		return (
			<Dialog open={isOpen} onOpenChange={(o) => !o && !saving && onClose()}>
				<AdaptiveDialog
					className={cn("flex flex-col gap-2 py-2", side && "flex-row")}
					unsavedChanges={unsaved}
					busy={saving}
				>
					{side ? (
						<>
							<div className="flex min-h-0 w-64 shrink-0 flex-col gap-2">
								<div className={hiddenWithKeyboard}>{header}</div>
								{controls}
								<div className="mt-auto flex flex-col gap-2">
									{warningsButton}
									{footer}
								</div>
							</div>
							{cardsArea}
						</>
					) : (
						<>
							{header}
							{controls}
							{cardsArea}
							{warningsButton}
							{footer}
						</>
					)}
					<MenuSheet
						isOpen={showWarnings && warnings.length > 0}
						onClose={() => setShowWarnings(false)}
						title={t("Warnings")}
					>
						{warningList}
						{blocked && <p className="text-xs text-muted-foreground">{blockingText}</p>}
					</MenuSheet>
					{priceDialog}
				</AdaptiveDialog>
			</Dialog>
		);
	}

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && !saving && onClose()}>
			<AdaptiveDialog
				className="flex h-[88vh] flex-col sm:max-w-6xl"
				unsavedChanges={unsaved}
				busy={saving}
			>
				{header}
				{!all ? (
					reading
				) : (
					<>
						<div className="flex flex-wrap items-center gap-2.5">
							<Input
								value={name}
								onChange={(e) => setName(e.target.value)}
								placeholder={t("List name")}
								aria-label={t("List name")}
								maxLength={60}
								className={cn("h-8 w-64 text-xs", unnamedField)}
							/>
							{unnamedWarning}
							{tally}
							{priceButton}
							<div className="relative ml-auto">
								<Icon
									icon="lucide:search"
									className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
								/>
								<Input
									value={filter}
									onChange={(e) => setFilter(e.target.value)}
									placeholder={t("Name or type…")}
									className="h-8 w-52 pl-7 text-xs"
								/>
							</div>
							<label className="flex items-center gap-1.5 text-xs">
								<Switch checked={onlyChosen} onCheckedChange={setOnlyChosen} />
								{t("Chosen only")}
							</label>
							<Button size="sm" variant="outline" onClick={() => setChoice(defaultChoice(all))}>
								{t("As in the deck")}
							</Button>
							<Button
								size="sm"
								variant="outline"
								onClick={() => setChoice({ commanders: [], cards: [] })}
							>
								{t("None##feminine")}
							</Button>
						</div>
						<div className="flex min-h-0 flex-1 gap-2.5">
							{commander && (
								<section className="flex w-56 shrink-0 flex-col gap-1.5 rounded-lg border p-2">
									<h4 className="flex items-center gap-1.5 text-xs font-semibold">
										<Icon icon="game-icons:crown" className="size-3.5 text-amber-500" />
										{t("Commander##card")}
									</h4>
									<ScrollArea className="min-h-0 flex-1">{commanderGrid}</ScrollArea>
								</section>
							)}
							<ScrollArea className="min-h-0 flex-1 rounded-lg border">{cardGrid}</ScrollArea>
						</div>
						{warnings.length > 0 && (
							<ScrollArea viewportClassName="max-h-24">{warningList}</ScrollArea>
						)}
					</>
				)}
				<DialogFooter className="items-center">
					{blocked && (
						<span className="mr-auto text-[11px] text-muted-foreground">{blockingText}</span>
					)}
					{!blocked && asksToAllow && (
						<span className="mr-auto flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
							<Icon icon="game-icons:erlenmeyer" className="size-3.5 shrink-0" />
							{t("To play it, turn on “Allow experimental cards” in the game.")}
						</span>
					)}
					{list && (
						<Button variant="outline" onClick={() => void toDelete()} disabled={saving}>
							<Icon icon="lucide:trash-2" className="size-4" />
							{t("Delete")}
						</Button>
					)}
					{cancelButton}
					{saveButton}
				</DialogFooter>
				{priceDialog}
			</AdaptiveDialog>
		</Dialog>
	);
}
