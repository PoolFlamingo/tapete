import { type ComponentProps, useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import type { PlayerId } from "@/bindings/PlayerId";
import type { TokenSource } from "@/bindings/TokenSource";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { searchUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { CardImage } from "../card-image";
import { fightingGhosts, seatName } from "../ghosts/logic";
import { closeLoose, type LooseCard, useLooseEnlarge } from "../loose-view";
import { performFor } from "../operations";
import { useScreen } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { tokenQuery } from "./token-query";

/** The quick tokens (`capturas/playgroup/75`): looked up on Scryfall by name. */
const QUICK_TOKENS = ["Treasure", "Food", "Clue", "Blood", "Map", "Powerstone"];
/** The helper ones, by their exact name on Scryfall: dungeons, blessing, day and night, the Ring… */
const HELP = [
	"Lost Mine of Phandelver",
	"Dungeon of the Mad Mage",
	"Tomb of Annihilation",
	"Undercity",
	"City's Blessing",
	"Day // Night",
	"The Ring",
	"The Monarch",
	"The Initiative",
];

/** The token sizes of «Create token», in px of width (the first, the usual one). */
export const TOKEN_SIZES = [100, 140, 190, 250] as const;

/** The next size up or down (`delta` ±1), within `TOKEN_SIZES`. */
export function nextTokenSize(current: number, delta: 1 | -1): number {
	const i = TOKEN_SIZES.findIndex((x) => x >= current);
	const at = i < 0 ? TOKEN_SIZES.length - 1 : i;
	return TOKEN_SIZES[Math.max(0, Math.min(TOKEN_SIZES.length - 1, at + delta))] ?? TOKEN_SIZES[0];
}

/**
 * A token to create: a click creates it and, with the mouse over it (with a finger, holding it),
 * it is read large on one side, like any card on the table.
 */
function TokenButton({
	card,
	onClick,
	...rest
}: { card: LooseCard | null } & Omit<ComponentProps<"button">, "type" | "className">) {
	const enlarge = useLooseEnlarge(card);
	return (
		<button
			type="button"
			className="overflow-hidden rounded-card hover:ring-2 hover:ring-primary"
			{...rest}
			{...enlarge}
			onClick={(e) => {
				closeLoose();
				onClick?.(e);
			}}
		/>
	);
}

/**
 * **Create token**: those of the deck's token section, the quick ones, the
 * helper ones, any from Scryfall (or a real card to copy it) and a free one.
 * Amount and "as a stack". The tokens can be enlarged to read them (remembered,
 * `table.tokenSize`) and the dialog, maximised.
 */
export function TokensDialog({ to: initialRecipient }: { to?: PlayerId }) {
	const { t, message: errorMessage } = useLang();
	// Whoever I play as: myself, or whoever's turn I control on their board.
	const me = useTable((s) => actingSeat(s) ?? 0);
	const players = useTable((s) => s.players);
	const general = useTable((s) => s.general);
	// Whoever has a battlefield: the players and, in solo play, the ghosts that fight.
	const seats = [
		...Object.values(players).map((j) => j.id),
		...fightingGhosts(general).map((f) => f.board.seat),
	];
	// For whom (Beast Within, Forbidden Orchard…): by default, that of the battlefield where it was opened.
	const [recipient, setRecipient] = useState<PlayerId>(initialRecipient ?? me);
	const fromDeck = useTable((s) => s.players[me]?.tokens ?? NONE);
	const [amount, setAmount] = useState(1);
	const [asPile, setAsPile] = useState(false);
	const [q, setQ] = useState("");
	const [onlyTokens, setOnlyTokens] = useState(true);
	const [results, setResults] = useState<CardSummary[]>([]);
	const [noResults, setNoResults] = useState(false);
	const [busy, setBusy] = useState(false);
	const [free, setFree] = useState({ name: "", power: "1", toughness: "1" });
	const size = useUi((s) => s.table.tokenSize);
	const [large, setLarge] = useState(false);
	const zoom = (delta: 1 | -1) =>
		useUi.getState().setTableSettings({ tokenSize: nextTokenSize(size, delta) });
	const cell = { width: size, height: Math.round(size * 1.4) };
	const close = () => useScreen.getState().open(null);

	const create = async (from: TokenSource) => {
		// The deck's ones belong to the player: for another one, they go as a card.
		const origin =
			from.type === "fromDeck" && recipient !== me && fromDeck[from.index]
				? ({ type: "card", origin: fromDeck[from.index] } as TokenSource)
				: from;
		const ok = await performFor(recipient, {
			type: "createToken",
			from: origin,
			amount: amount,
			pile: asPile,
			pos: null,
		});
		if (ok) close();
	};
	/** Searches Scryfall; `onFail` is called instead of warning if there is no connection. */
	const search = async (text: string, tokens: boolean, onFail?: () => void) => {
		if (!text.trim()) return;
		setBusy(true);
		try {
			const base = tokenQuery(text);
			const query = tokens ? `${base} (t:token OR t:emblem OR t:dungeon OR t:card)` : base;
			const r = await call("card_search", { q: query, lang: null, highresOnly: false });
			setResults(r);
			setNoResults(r.length === 0);
		} catch (e) {
			if (onFail) onFail();
			else toast.error(errorMessage(e));
		} finally {
			setBusy(false);
		}
	};
	const fromScryfall = async (id: string) => {
		setBusy(true);
		try {
			const origin = await call("table_scryfall_origin", { scryfallId: id });
			await create({ type: "card", origin: origin });
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setBusy(false);
		}
	};

	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog
				className={cn(large ? "sm:h-[92vh] sm:max-w-[94vw]" : "sm:max-w-4xl", "flex flex-col")}
				unsavedChanges={false}
				busy={busy}
			>
				<DialogHeader>
					<DialogTitle className="flex items-center gap-1.5 pr-8">
						<span className="min-w-0 flex-1 truncate">{t("Create token")}</span>
						<WithTooltip content={t("Smaller tokens")}>
							<Button
								size="icon-sm"
								variant="ghost"
								aria-label={t("Smaller tokens")}
								disabled={size <= TOKEN_SIZES[0]}
								onClick={() => zoom(-1)}
							>
								<Icon icon="lucide:zoom-out" className="size-4" />
							</Button>
						</WithTooltip>
						<WithTooltip content={t("Larger tokens")}>
							<Button
								size="icon-sm"
								variant="ghost"
								aria-label={t("Larger tokens")}
								disabled={size >= TOKEN_SIZES[TOKEN_SIZES.length - 1]}
								onClick={() => zoom(1)}
							>
								<Icon icon="lucide:zoom-in" className="size-4" />
							</Button>
						</WithTooltip>
						<WithTooltip content={large ? t("Restore size") : t("Maximise")}>
							<Button
								size="icon-sm"
								variant="ghost"
								aria-label={large ? t("Restore size") : t("Maximise")}
								className="max-sm:hidden"
								onClick={() => setLarge(!large)}
							>
								<Icon icon={large ? "lucide:minimize-2" : "lucide:maximize-2"} className="size-4" />
							</Button>
						</WithTooltip>
					</DialogTitle>
					<DialogDescription>
						{recipient === me
							? t("It appears on your battlefield. Click the one you want to create.")
							: t("It appears on {who}'s battlefield. Click the one you want to create.", {
									who: seatName({ players, general }, recipient, t),
								})}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-wrap items-center gap-2.5 text-xs">
					<span>{t("Amount")}</span>
					<NumberField
						value={amount}
						onChange={(v) => setAmount(v ?? 1)}
						min={1}
						max={asPile ? 1000 : 100}
						step={1}
						ariaLabel={t("Amount")}
					/>
					<label className="flex items-center gap-1.5">
						<Switch checked={asPile} onCheckedChange={setAsPile} />
						{t("As a pile")}
					</label>
					{seats.length > 1 && (
						<div className="ml-auto flex items-center gap-1.5">
							<span>{t("For")}</span>
							<SelectField
								value={String(recipient)}
								options={seats.map((id) => {
									const name = seatName({ players, general }, id, t);
									return { value: String(id), label: id === me ? `${name} (${t("you")})` : name };
								})}
								onChange={(v) => setRecipient(Number(v))}
								ariaLabel={t("For")}
							/>
						</div>
					)}
				</div>
				<ScrollArea
					className={cn(large && "min-h-0 flex-1")}
					viewportClassName={large ? "max-h-[78vh]" : "max-h-[65vh]"}
				>
					<div className="flex flex-col gap-2.5 p-1">
						{fromDeck.length > 0 && (
							<section className="flex flex-col gap-1.5">
								<h4 className="text-xs font-semibold">{t("From your deck")}</h4>
								<div className="flex flex-wrap gap-2.5">
									{fromDeck.map((f, i) => (
										<TokenButton
											// The variants of a token share a name.
											key={`${f.name}-${i}`}
											card={{
												key: `deck:${i}`,
												name: f.name,
												faces: f.faces.length > 0 ? f.faces : [f.back],
											}}
											onClick={() => void create({ type: "fromDeck", index: i })}
											style={cell}
										>
											<CardImage
												image={f.faces[0] ?? f.back}
												width={size > 140 ? 488 : 244}
												name={f.name}
											/>
										</TokenButton>
									))}
								</div>
							</section>
						)}
						<section className="flex flex-col gap-1.5">
							<h4 className="text-xs font-semibold">{t("Quick and helper tokens")}</h4>
							<div className="flex flex-wrap gap-1.5">
								{[...QUICK_TOKENS, ...HELP].map((n) => (
									<Button
										key={n}
										size="sm"
										variant="outline"
										className="h-7 text-[11px]"
										onClick={() => {
											setQ(n);
											// Without Scryfall, the quick one still comes out: generic, with its name.
											void search(`!"${n}"`, false, () => {
												toast.info(t("Offline: the token appears without an image."));
												void create({
													type: "free",
													name: n,
													power: null,
													toughness: null,
													colors: [],
												});
											});
										}}
									>
										{n}
									</Button>
								))}
							</div>
						</section>
						<section className="flex flex-col gap-1.5" data-filter="">
							<h4 className="text-xs font-semibold">{t("Search Scryfall")}</h4>
							<div className="flex items-center gap-2.5">
								<Input
									value={q}
									onChange={(e) => setQ(e.target.value)}
									onKeyDown={(e) => e.key === "Enter" && void search(q, onlyTokens)}
									placeholder={t("Token name, or a card name to copy it…")}
									className="h-7 text-xs"
								/>
								<label className="flex shrink-0 items-center gap-1.5 text-xs">
									<Switch checked={onlyTokens} onCheckedChange={setOnlyTokens} />
									{t("Tokens only")}
								</label>
								<Button size="sm" onClick={() => void search(q, onlyTokens)} disabled={busy}>
									{busy ? (
										<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
									) : (
										<Icon icon="lucide:search" className="size-3.5" />
									)}
								</Button>
							</div>
							{noResults && (
								<p className="text-xs text-muted-foreground">
									{t("Scryfall found nothing. Try the name of the token, like “Beast”.")}
								</p>
							)}
							{results.length > 0 && (
								<div className="flex flex-wrap gap-2.5">
									{results.slice(0, 60).map((r) => (
										<TokenButton
											key={r.id}
											card={r.thumb ? { key: r.id, name: r.name, thumb: r.thumb } : null}
											disabled={busy}
											onClick={() => void fromScryfall(r.id)}
											style={{ width: size }}
										>
											{r.thumb ? (
												<img src={searchUrl(r.thumb)} alt={r.name} loading="lazy" />
											) : (
												r.name
											)}
										</TokenButton>
									))}
								</div>
							)}
						</section>
						<section className="flex flex-col gap-1.5">
							<h4 className="text-xs font-semibold">{t("A custom one")}</h4>
							<div className="flex items-center gap-2.5">
								<Input
									value={free.name}
									onChange={(e) => setFree({ ...free, name: e.target.value })}
									placeholder={t("Name")}
									maxLength={60}
									className="h-7 text-xs"
								/>
								<Input
									value={free.power}
									onChange={(e) => setFree({ ...free, power: e.target.value })}
									className="h-7 w-14 text-center text-xs"
								/>
								<span>/</span>
								<Input
									value={free.toughness}
									onChange={(e) => setFree({ ...free, toughness: e.target.value })}
									className="h-7 w-14 text-center text-xs"
								/>
								<Button
									size="sm"
									disabled={!free.name.trim()}
									onClick={() =>
										void create({
											type: "free",
											name: free.name.trim(),
											power: free.power.trim() || null,
											toughness: free.toughness.trim() || null,
											colors: [],
										})
									}
								>
									{t("Create")}
								</Button>
							</div>
						</section>
					</div>
				</ScrollArea>
			</AdaptiveDialog>
		</Dialog>
	);
}
