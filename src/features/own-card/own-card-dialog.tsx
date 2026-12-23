import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { DeckCard } from "@/bindings/DeckCard";
import type { OwnFace } from "@/bindings/OwnFace";
import type { OwnSheet } from "@/bindings/OwnSheet";
import type { OwnSummary } from "@/bindings/OwnSummary";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { designIsItsImage } from "@/features/design/groups";
import { cardById } from "@/features/preview/card-actions";
import { TextWithSymbols } from "@/features/search/mana-symbols";
import { COLORS, RARITIES } from "@/features/stats/texts";
import { encodeParams, NEUTRAL_EDITS, thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { copiesOf, createCard, writeCard } from "./actions";
import {
	EMPTY_SHEET,
	fill,
	foundSomething,
	OWN_LAYOUTS,
	toSend,
	withFace,
	withLayout,
} from "./sheet";
import {
	figuresOf,
	subtypesOf,
	TYPE_WORDS,
	type TypeWord,
	toggleType,
	typesOf,
	withSubtypes,
} from "./type-line";

/**
 * **The sheet of an experimental card**: which card an unlinked image is (name, cost, type, text,
 * power…), or a new one made from nothing. By hand, pasting the text of a spoiler or reading the
 * image. Rust understands what is written, paints the proxy and keeps the data with the card
 * (`DeckCard.ownData`), and from there the statistics, the editor and the table use it.
 */
export function OwnCardDialog() {
	const dialog = useUi((s) => s.dialog);
	const own = dialog?.kind === "ownCard" ? dialog : null;
	const card = own?.id ? cardById(own.id) : undefined;
	return (
		<Dialog open={!!own} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{own && (
				<Content
					key={own.id ?? "new"}
					card={card}
					at={own.at}
					slot={own.slot}
					design={own.design ?? false}
				/>
			)}
		</Dialog>
	);
}

/** How long the writing rests before Rust says what it understands. */
const SUMMARY_WAIT_MS = 200;

const FIELD = "h-8 text-xs [[data-touch]_&]:h-11";
const AREA =
	"min-h-24 w-full resize-y rounded-md border border-input bg-transparent px-2.5 py-2 text-xs shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 dark:bg-input/30";
const LABEL = "text-[11px] font-medium text-muted-foreground";

function Content({
	card,
	at,
	slot,
	design,
}: {
	card?: DeckCard;
	at?: number;
	slot?: string;
	design: boolean;
}) {
	const { t, message } = useLang();
	const settings = useDeck((s) => s.deck?.settings);
	const [sheet, setSheet] = useState<OwnSheet>(EMPTY_SHEET);
	const [original, setOriginal] = useState<OwnSheet>(EMPTY_SHEET);
	const [face, setFace] = useState(0);
	const [copies, setCopies] = useState(1);
	const [summary, setSummary] = useState<OwnSummary | null>(null);
	const [pasting, setPasting] = useState(false);
	const [pasted, setPasted] = useState("");
	const [busy, setBusy] = useState<"read" | "save" | null>(null);

	useEffect(() => {
		if (!card) return;
		call("own_card_sheet", { card })
			.then((s) => {
				setSheet(s);
				setOriginal(s);
			})
			.catch((e) => toast.error(message(e)));
		// Only on open: from there on what counts is what is being written.
	}, []);

	useEffect(() => {
		let current = true;
		const id = setTimeout(() => {
			call("own_card_summary", { sheet: toSend(sheet) })
				.then((s) => current && setSummary(s))
				.catch(() => {});
		}, SUMMARY_WAIT_MS);
		return () => {
			current = false;
			clearTimeout(id);
		};
	}, [sheet]);

	const changed = JSON.stringify(sheet) !== JSON.stringify(original);
	const state = { inProgress: busy !== null, unsaved: changed || pasted.trim() !== "" };
	useCloseGuardState(state);

	// The photo: what the card shows or, designed over it, the one it had. A proxy painted here has
	// nothing to be read.
	const photo =
		card && !designIsItsImage(card) ? (card.design?.before.front ?? card.front ?? null) : null;
	const f = sheet.faces[face] ?? sheet.faces[0];
	const change = (c: Partial<OwnFace>) => setSheet((s) => withFace(s, face, c));

	const put = (read: OwnSheet) => {
		if (!foundSomething(read)) return false;
		setSheet((s) => fill(s, read));
		setFace(0);
		return true;
	};
	const paste = async () => {
		try {
			if (!put(await call("own_card_parse", { text: pasted })))
				return toast.warning(t("There's nothing in that text that looks like a card."));
			setPasted("");
			setPasting(false);
		} catch (e) {
			toast.error(message(e));
		}
	};
	const read = async () => {
		if (!photo) return;
		setBusy("read");
		try {
			if (put(await call("own_card_read_image", { blob: photo.blob })))
				toast.info(t("Check what was read: the cost has to be written by hand."));
			else toast.warning(t("Nothing could be read in the image."));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(null);
		}
	};

	const save = async (thenDesign: boolean) => {
		setBusy("save");
		try {
			const name = sheet.faces[0]?.name.trim() ?? "";
			let id = card?.id ?? null;
			if (id) await writeCard(id, toSend(sheet));
			else id = await createCard(toSend(sheet), copies, { at, slot });
			useUi
				.getState()
				.announce(
					card
						? t("Card data saved: {card}", { card: name })
						: t("{n} copies of {card} added", { n: copies, card: name }),
				);
			useUi.getState().open(null);
			if (thenDesign && id) useUi.getState().design(id);
		} catch (e) {
			toast.error(message(e));
			setBusy(null);
		}
	};

	const sameCard = card ? copiesOf(useDeck.getState().deck?.cards ?? [], card.id).length : 1;
	const ready = busy === null && !!sheet.faces[0]?.name.trim();

	return (
		<AdaptiveDialog
			className="flex max-h-[88vh] flex-col sm:max-w-3xl"
			busy={state.inProgress}
			unsavedChanges={state.unsaved}
		>
			<DialogHeader>
				<DialogTitle>{card ? t("Card data") : t("New experimental card")}</DialogTitle>
				<DialogDescription>
					{card
						? t(
								"Say which card this is. The statistics, the proxy editor and the table use this data.",
							)
						: t(
								"A card made from scratch: write its data and its proxy is painted on its own. You can design it or give it an image later.",
							)}
				</DialogDescription>
			</DialogHeader>
			<DialogBody className="min-h-64">
				<div className="flex flex-col gap-4 p-1 sm:flex-row">
					{photo && settings && (
						<div className="mx-auto aspect-[63/88] w-40 shrink-0 self-start overflow-hidden rounded-card bg-muted sm:sticky sm:top-1 sm:mx-0 sm:w-60">
							<img
								src={thumbnailUrl(photo.blob, encodeParams(settings, NEUTRAL_EDITS, false, 0), 488)}
								alt={card?.meta.name ?? ""}
								className="size-full object-cover"
							/>
						</div>
					)}
					<div className="flex min-w-0 flex-1 flex-col gap-3">
						<div className="flex flex-wrap gap-1.5">
							<Button
								size="sm"
								variant={pasting ? "secondary" : "outline"}
								aria-expanded={pasting}
								onClick={() => setPasting((v) => !v)}
							>
								<Icon icon="ph:clipboard-text" />
								{t("Paste its text")}
							</Button>
							{photo && (
								<Button size="sm" variant="outline" onClick={read} disabled={busy !== null}>
									<Icon
										icon={busy === "read" ? "lucide:loader-2" : "lucide:scan-text"}
										className={cn(busy === "read" && "animate-spin")}
									/>
									{t("Read it from the image")}
								</Button>
							)}
						</div>
						{pasting && (
							<div className="flex flex-col gap-1.5 rounded-lg border bg-muted/40 p-2.5">
								<textarea
									autoFocus
									value={pasted}
									onChange={(e) => setPasted(e.target.value)}
									rows={6}
									aria-label={t("Paste its text")}
									placeholder={
										"Captain Example {1}{G}{W}{U}\nLegendary Creature — Merfolk Pirate\nVigilance\n3/3"
									}
									className={AREA}
								/>
								<div className="flex items-center gap-2">
									<p className="flex-1 text-[11px] text-muted-foreground">
										{t(
											"The text of a spoiler: name, cost, type, rules and power. It's spread over the fields and you can correct it.",
										)}
									</p>
									<Button size="sm" onClick={paste} disabled={!pasted.trim()}>
										{t("Fill in")}
									</Button>
								</div>
							</div>
						)}
						<Row label={t("Layout")}>
							<SelectField
								value={sheet.layout}
								onChange={(v) => {
									setSheet((s) => withLayout(s, v));
									setFace(0);
								}}
								options={OWN_LAYOUTS.map((l) => ({ value: l.value, label: t(l.label) }))}
								ariaLabel={t("Layout")}
								width="w-48"
							/>
						</Row>
						{sheet.layout !== "normal" && (
							<ToggleGroup
								type="single"
								variant="outline"
								size="sm"
								value={String(face)}
								onValueChange={(v) => v && setFace(Number(v))}
								className="w-full"
							>
								{[0, 1].map((i) => (
									<ToggleGroupItem key={i} value={String(i)} className="min-w-0 flex-1 text-xs">
										<span className="truncate">
											{sheet.faces[i]?.name || t("Face {n}", { n: i + 1 })}
										</span>
									</ToggleGroupItem>
								))}
							</ToggleGroup>
						)}
						{f && (
							<FaceFields
								key={face}
								f={f}
								onChange={change}
								understood={summary?.faces[face] ?? null}
							/>
						)}
						<Row label={t("Rarity")}>
							<SelectField
								value={sheet.rarity || "common"}
								onChange={(rarity) => setSheet((s) => ({ ...s, rarity }))}
								options={Object.entries(RARITIES).map(([value, name]) => ({
									value,
									label: t(name),
								}))}
								ariaLabel={t("Rarity")}
							/>
						</Row>
						{!card && (
							<Row label={t("Copies")}>
								<NumberField
									value={copies}
									onChange={(v) => setCopies(Math.min(99, Math.max(1, Math.round(v ?? 1))))}
									min={1}
									max={99}
									step={1}
									width="w-16"
									ariaLabel={t("Copies")}
								/>
							</Row>
						)}
						{summary && <Understood s={summary} />}
					</div>
				</div>
			</DialogBody>
			<DialogFooter className="items-center">
				{sameCard > 1 && (
					<span className="mr-auto text-xs text-muted-foreground">
						{t("It applies to its {n} copies.", { n: sameCard })}
					</span>
				)}
				<Button size="sm" variant="outline" onClick={() => save(true)} disabled={!ready}>
					<Icon icon="lucide:brush" />
					{t("Save and design")}
				</Button>
				<Button size="sm" onClick={() => save(false)} disabled={!ready}>
					{busy === "save" ? (
						<Icon icon="lucide:loader-2" className="animate-spin" />
					) : (
						<Icon icon={card ? "lucide:save" : "lucide:plus"} />
					)}
					{card || design ? t("Save") : t("Add to the deck")}
				</Button>
			</DialogFooter>
		</AdaptiveDialog>
	);
}

/** The fields of one face. */
function FaceFields({
	f,
	onChange,
	understood,
}: {
	f: OwnFace;
	onChange: (c: Partial<OwnFace>) => void;
	understood: OwnSummary["faces"][number] | null;
}) {
	const { t } = useLang();
	const names: Record<TypeWord, string> = {
		Token: t("Token"),
		Basic: t("Basic##type"),
		Legendary: t("Legendary"),
		Snow: t("Snow##type"),
		Kindred: t("Kindred"),
		Enchantment: t("Enchantment"),
		Artifact: t("Artifact"),
		Land: t("Land"),
		Creature: t("Creature"),
		Planeswalker: t("Planeswalker"),
		Battle: t("Battle"),
		Instant: t("Instant"),
		Sorcery: t("Sorcery"),
	};
	const types = useMemo(() => typesOf(f.typeLine), [f.typeLine]);
	const figures = figuresOf(f.typeLine);
	const badCost = f.manaCost.trim() !== "" && understood?.cost === null;

	return (
		<div className="flex flex-col gap-3">
			<div className="grid grid-cols-[minmax(0,1fr)_minmax(0,9rem)] gap-2">
				<label className="flex flex-col gap-1">
					<span className={LABEL}>{t("Name")}</span>
					<Input
						value={f.name}
						onChange={(e) => onChange({ name: e.target.value })}
						className={FIELD}
						spellCheck={false}
					/>
				</label>
				<label className="flex flex-col gap-1">
					<span className={cn(LABEL, "flex items-center justify-between gap-1")}>
						{t("Mana cost")}
						{understood?.cost && (
							<span className="text-foreground">
								<TextWithSymbols text={understood.cost} />
							</span>
						)}
					</span>
					<Input
						value={f.manaCost}
						onChange={(e) => onChange({ manaCost: e.target.value })}
						placeholder="1GWU"
						className={FIELD}
						aria-invalid={badCost}
						spellCheck={false}
						autoCapitalize="characters"
					/>
				</label>
			</div>
			{badCost && (
				<p className="-mt-1.5 text-[11px] text-destructive">
					{t("That cost isn't understood: write it like 1GWU or {example}.", {
						example: "{1}{G}{W}{U}",
					})}
				</p>
			)}
			<fieldset className="flex flex-col gap-1.5">
				<legend className={cn(LABEL, "mb-1")}>{t("Type")}</legend>
				<div className="flex flex-wrap gap-1">
					{TYPE_WORDS.map((w) => {
						const on = types.includes(w);
						return (
							<Button
								key={w}
								type="button"
								size="xs"
								variant={on ? "default" : "outline"}
								aria-pressed={on}
								className="rounded-full"
								onClick={() => onChange({ typeLine: toggleType(f.typeLine, w) })}
							>
								{names[w]}
							</Button>
						);
					})}
				</div>
				<Input
					value={subtypesOf(f.typeLine)}
					onChange={(e) => onChange({ typeLine: withSubtypes(f.typeLine, e.target.value) })}
					placeholder={t("Subtypes, in English: Merfolk Pirate")}
					aria-label={t("Subtypes")}
					className={FIELD}
					spellCheck={false}
				/>
			</fieldset>
			<label className="flex flex-col gap-1">
				<span className={LABEL}>{t("Rules text")}</span>
				<textarea
					value={f.rules}
					onChange={(e) => onChange({ rules: e.target.value })}
					rows={5}
					placeholder={"{T}: Add {G}."}
					className={AREA}
				/>
				<span className="text-[11px] text-muted-foreground">
					{t(
						"Better in English: that's how the statistics and the table recognize what it does. The symbols go in braces: {symbols}.",
						{ symbols: "{T} {G}" },
					)}
				</span>
			</label>
			{figures === "pt" && (
				<div className="flex items-end gap-1.5">
					<Figure label={t("Power")} value={f.power} onChange={(power) => onChange({ power })} />
					<span className="pb-1.5 text-muted-foreground">/</span>
					<Figure
						label={t("Toughness")}
						value={f.toughness}
						onChange={(toughness) => onChange({ toughness })}
					/>
				</div>
			)}
			{figures === "loyalty" && (
				<Figure
					label={t("Loyalty")}
					value={f.loyalty}
					onChange={(loyalty) => onChange({ loyalty })}
				/>
			)}
			{figures === "defense" && (
				<Figure
					label={t("Defense")}
					value={f.defense}
					onChange={(defense) => onChange({ defense })}
				/>
			)}
			{/* The color comes from the cost: only what has none (a token, a back face) says it. */}
			{!f.manaCost.trim() && !types.includes("Land") && (
				<Row label={t("Colours")}>
					<div className="flex gap-1">
						{["W", "U", "B", "R", "G"].map((c) => {
							const on = f.colors.includes(c);
							return (
								<Button
									key={c}
									type="button"
									size="icon-xs"
									variant="ghost"
									aria-pressed={on}
									aria-label={t(COLORS[c]?.name ?? c)}
									className={cn(
										"rounded-full text-[10px] font-bold",
										COLORS[c]?.chip,
										on ? "ring-2 ring-primary" : "opacity-40",
									)}
									onClick={() =>
										onChange({
											colors: on ? f.colors.filter((x) => x !== c) : [...f.colors, c],
										})
									}
								>
									{c}
								</Button>
							);
						})}
					</div>
				</Row>
			)}
		</div>
	);
}

function Figure({
	label,
	value,
	onChange,
}: {
	label: string;
	value: string;
	onChange: (v: string) => void;
}) {
	return (
		<label className="flex w-20 flex-col gap-1">
			<span className={cn(LABEL, "truncate")}>{label}</span>
			<Input
				value={value}
				onChange={(e) => onChange(e.target.value)}
				maxLength={5}
				className={cn(FIELD, "text-center")}
				spellCheck={false}
			/>
		</label>
	);
}

/** What the app gets from the sheet: what the statistics will count. */
function Understood({ s }: { s: OwnSummary }) {
	const { t } = useLang();
	const missing = s.faces.some((f) => f.typeLine === null);
	return (
		<div className="flex flex-col gap-1 rounded-lg border bg-muted/40 p-2.5 text-[11px]">
			<span className="flex flex-wrap items-center gap-x-3 gap-y-1">
				<span>
					{t("Mana value")}: <b>{s.manaValue}</b>
				</span>
				<span>
					{t("Colour identity")}:{" "}
					<TextWithSymbols
						text={(s.colorIdentity.length ? s.colorIdentity : ["C"]).map((c) => `{${c}}`).join("")}
					/>
				</span>
				{s.keywords.length > 0 && (
					<span>
						{t("Keywords")}: {s.keywords.join(", ")}
					</span>
				)}
			</span>
			{missing && (
				<span className="text-amber-600 dark:text-amber-300">
					{t("Without a type, the statistics and the table can't tell what it is.")}
				</span>
			)}
		</div>
	);
}
