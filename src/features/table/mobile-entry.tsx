import type { ReactNode } from "react";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import { Row } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectSeparator,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { cn } from "@/lib/utils";
import { MAX_NAME_LENGTH } from "./name";

/** The game list selector's value for the whole deck (Radix does not accept ""). */
export const WHOLE_DECK = "*";

/**
 * **The start panel of "Play" on mobile**: just enough to start, always in view
 * (at the bottom upright, on the right sideways) so that the decks keep the rest
 * of the screen. How to play, the format and the list go here; the rest (name,
 * life, mulligan, opponents, assists) in the "Options" sheet, with the same
 * tabs as on desktop.
 */
export function MobileStartPanel({
	side,
	modes,
	instead,
	extra,
	saved: savedGame,
	name,
	onName,
	format,
	formats,
	onFormat,
	lists,
	count,
	listId,
	onList,
	asksForList: requiresList,
	withoutList: noList,
	onNewList,
	onEditList,
	options,
	openOnes: areOpen,
	onOpenOnes: onOpenChange,
	buttons,
}: {
	/** Sideways (the phone in landscape): a column on the right with its own scroll. */
	side: boolean;
	/** Solo, local or online. */
	modes: ReactNode;
	/** With nothing to choose here (a local game is set up in its dialog), what is said instead. */
	instead: string | null;
	/** What goes at the very top (returning to an online game). */
	extra?: ReactNode;
	saved: { text: string; follow: () => void; discard: () => void; busy: boolean } | null;
	name: string;
	onName: (v: string) => void;
	format: Format;
	formats: { value: Format; label: string }[];
	onFormat: (f: Format) => void;
	/** The chosen deck's lists (`null`: no deck or they have not arrived yet). */
	lists: DeckGameLists | null;
	/** The cards the whole deck plays. */
	count: number;
	listId: string | null;
	onList: (id: string | null) => void;
	asksForList: boolean;
	withoutList: boolean;
	onNewList: () => void;
	onEditList: () => void;
	/** The fields of the "Options" sheet. */
	options: ReactNode;
	openOnes: boolean;
	onOpenOnes: (v: boolean) => void;
	/** The start buttons. */
	buttons: ReactNode;
}) {
	const { t } = useLang();
	const noListAtAll = requiresList && (lists?.lists.length ?? 0) === 0;
	const fields = (
		<div className="flex flex-col gap-2">
			{savedGame && (
				<div className="flex min-w-0 items-center gap-2 rounded-lg border border-primary/40 bg-primary/5 py-1 pr-1 pl-2.5">
					<div className="flex min-w-0 flex-1 flex-col">
						<span className="truncate text-xs font-semibold">{t("Unfinished game")}</span>
						<span className="truncate text-[11px] text-muted-foreground">{savedGame.text}</span>
					</div>
					<Button size="sm" disabled={savedGame.busy} onClick={savedGame.follow}>
						<Icon icon="lucide:play" />
						{t("Resume")}
					</Button>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Discard")}
						onClick={savedGame.discard}
					>
						<Icon icon="lucide:trash-2" />
					</Button>
				</div>
			)}
			{modes}
			{instead ? (
				<p className="flex min-h-10 items-center text-[11px] text-muted-foreground">{instead}</p>
			) : (
				<div
					className={cn("flex min-w-0 items-center gap-1.5", side && "flex-wrap")}
					data-tutorial="table-list"
				>
					<div className="flex min-w-0 flex-[4] basis-0">
						<Dropdown
							value={format}
							onChange={(v) => onFormat(v as Format)}
							options={formats}
							label={t("Format")}
						/>
					</div>
					{/* Sideways it goes in its own row: there is height to spare and the name reads in full. */}
					<div className={cn("flex min-w-0 flex-[5] basis-0", side && "order-last basis-full")}>
						{!lists ? (
							<Dropdown value="" onChange={() => {}} options={[]} label="" disabled />
						) : noListAtAll ? (
							<Button variant="outline" className="h-10 w-full min-w-0 flex-1" onClick={onNewList}>
								<Icon icon="lucide:plus" />
								<span className="truncate">{t("New list…")}</span>
							</Button>
						) : (
							<Dropdown
								value={listId ?? WHOLE_DECK}
								onChange={(v) => onList(v === WHOLE_DECK ? null : v)}
								label={t("Game list")}
								// Creating and editing lists, at the end of the dropdown itself: without another
								// button beside it, the chosen list fits whole.
								actions={[
									{
										value: ":new",
										label: t("New list…"),
										icon: "lucide:plus",
										run: onNewList,
									},
									...(listId
										? [
												{
													value: ":edit",
													label: t("Edit…"),
													icon: "lucide:pencil",
													run: onEditList,
												},
											]
										: []),
								]}
								options={[
									...(requiresList
										? []
										: [
												{
													value: WHOLE_DECK,
													label: t("Whole deck ({n})", { n: count }),
												},
											]),
									...lists.lists.map((l) => ({ value: l.id, label: l.name })),
								]}
							/>
						)}
					</div>
					<Button
						size="icon-sm"
						variant="outline"
						onClick={() => onOpenChange(true)}
						aria-label={t("Options")}
						className="size-10 shrink-0"
					>
						<Icon icon="lucide:sliders-horizontal" />
					</Button>
				</div>
			)}
			{!instead && noList && lists && (
				<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
					<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
					{t(
						"This deck has {n} cards and Commander is played with 100: make a list with the commander and 99 more.",
						{ n: count },
					)}
				</p>
			)}
		</div>
	);
	return (
		<aside
			className={cn(
				"flex min-h-0 min-w-0 shrink-0 flex-col gap-1.5 bg-background p-2",
				side ? "w-80 border-l" : "w-full border-t",
			)}
		>
			{extra}
			{side ? (
				// Sideways there is no height for everything: the fields scroll and the buttons do not.
				<ScrollArea className="-mx-2 min-h-0 flex-1">
					<div className="px-2">{fields}</div>
				</ScrollArea>
			) : (
				fields
			)}
			{buttons}
			<MenuSheet isOpen={areOpen} onClose={() => onOpenChange(false)} title={t("Game options")}>
				<Row label={t("Your name")}>
					<Input
						value={name}
						onChange={(e) => onName(e.target.value)}
						placeholder={t("Player")}
						maxLength={MAX_NAME_LENGTH}
						className="h-10 w-44 text-sm"
					/>
				</Row>
				{options}
			</MenuSheet>
		</aside>
	);
}

/** A dropdown spanning its whole cell and a finger's height. */
function Dropdown({
	value,
	onChange,
	options,
	label,
	disabled,
	actions = [],
}: {
	value: string;
	onChange: (v: string) => void;
	options: { value: string; label: string }[];
	label: string;
	disabled?: boolean;
	/** Rows that do something instead of being chosen (the value does not change). */
	actions?: { value: string; label: string; icon: string; run: () => void }[];
}) {
	const choose = (v: string) => {
		const action = actions.find((a) => a.value === v);
		if (action) action.run();
		else onChange(v);
	};
	return (
		<Select value={value} onValueChange={choose} disabled={disabled}>
			<SelectTrigger
				className="h-10 w-full min-w-0 px-2.5 text-sm [&_[data-slot=select-value]]:block [&_[data-slot=select-value]]:truncate"
				aria-label={label}
			>
				<SelectValue />
			</SelectTrigger>
			<SelectContent>
				{options.map((o) => (
					<SelectItem key={o.value} value={o.value} className="text-sm">
						{o.label}
					</SelectItem>
				))}
				{actions.length > 0 && <SelectSeparator />}
				{actions.map((a) => (
					<SelectItem key={a.value} value={a.value} className="text-sm">
						<Icon icon={a.icon} />
						{a.label}
					</SelectItem>
				))}
			</SelectContent>
		</Select>
	);
}
