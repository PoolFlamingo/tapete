import { useState } from "react";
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
import { searchUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { NONE, useTable } from "@/stores/table-store";
import { CardImage } from "../card-image";
import { performFor } from "../operations";
import { useScreen } from "../screen";
import { tokenQuery } from "./token-query";

/** The quick tokens (`capturas/playgroup/75`): looked up on Scryfall by name. */
const QUICK_TOKENS = ["Treasure", "Food", "Clue", "Blood", "Map", "Powerstone"];
/** The helper ones: dungeons, blessing, day and night, the Ring… */
const HELP = [
	"Lost Mine of Phandelver",
	"Dungeon of the Mad Mage",
	"Tomb of Annihilation",
	"Undercity",
	"The City's Blessing",
	"Day // Night",
	"The Ring",
	"The Monarch",
	"The Initiative",
];

/**
 * **Create token**: those of the deck's token section, the quick ones, the
 * helper ones, any from Scryfall (or a real card to copy it) and a free one.
 * Amount and "as a stack".
 */
export function TokensDialog({ to: initialRecipient }: { to?: PlayerId }) {
	const { t, message: errorMessage } = useLang();
	const me = useTable((s) => s.me ?? 0);
	const players = useTable((s) => s.players);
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
	const [free, setFree] = useState({ nombre: "", fuerza: "1", resistencia: "1" });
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
			const query = tokens ? `${base} (t:token OR t:emblem OR t:dungeon)` : base;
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
			<AdaptiveDialog className="sm:max-w-3xl" unsavedChanges={false} busy={busy}>
				<DialogHeader>
					<DialogTitle>{t("Create token")}</DialogTitle>
					<DialogDescription>
						{recipient === me
							? t("It appears on your battlefield. Click the one you want to create.")
							: t("It appears on {quien}'s battlefield. Click the one you want to create.", {
									quien: players[recipient]?.name ?? "",
								})}
					</DialogDescription>
				</DialogHeader>
				<div className="flex items-center gap-2.5 text-xs">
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
					{Object.keys(players).length > 1 && (
						<div className="ml-auto flex items-center gap-1.5">
							<span>{t("For")}</span>
							<SelectField
								value={String(recipient)}
								options={Object.values(players).map((j) => ({
									value: String(j.id),
									label: j.id === me ? `${j.name} (${t("you")})` : j.name,
								}))}
								onChange={(v) => setRecipient(Number(v))}
								ariaLabel={t("For")}
							/>
						</div>
					)}
				</div>
				<ScrollArea viewportClassName="max-h-[60vh]">
					<div className="flex flex-col gap-2.5 p-1">
						{fromDeck.length > 0 && (
							<section className="flex flex-col gap-1.5">
								<h4 className="text-xs font-semibold">{t("From your deck")}</h4>
								<div className="flex flex-wrap gap-2.5">
									{fromDeck.map((f, i) => (
										<button
											// The variants of a token share a name.
											key={`${f.name}-${i}`}
											type="button"
											onClick={() => void create({ type: "fromDeck", index: i })}
											className="h-[140px] w-[100px] overflow-hidden rounded-carta hover:ring-2 hover:ring-primary"
										>
											<CardImage image={f.faces[0] ?? f.back} width={244} name={f.name} />
										</button>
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
						<section className="flex flex-col gap-1.5" data-filtro="">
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
										<button
											key={r.id}
											type="button"
											disabled={busy}
											onClick={() => void fromScryfall(r.id)}
											className="w-[100px] overflow-hidden rounded-carta hover:ring-2 hover:ring-primary"
										>
											{r.thumb ? (
												<img src={searchUrl(r.thumb)} alt={r.name} loading="lazy" />
											) : (
												r.name
											)}
										</button>
									))}
								</div>
							)}
						</section>
						<section className="flex flex-col gap-1.5">
							<h4 className="text-xs font-semibold">{t("A custom one")}</h4>
							<div className="flex items-center gap-2.5">
								<Input
									value={free.nombre}
									onChange={(e) => setFree({ ...free, nombre: e.target.value })}
									placeholder={t("Name")}
									maxLength={60}
									className="h-7 text-xs"
								/>
								<Input
									value={free.fuerza}
									onChange={(e) => setFree({ ...free, fuerza: e.target.value })}
									className="h-7 w-14 text-center text-xs"
								/>
								<span>/</span>
								<Input
									value={free.resistencia}
									onChange={(e) => setFree({ ...free, resistencia: e.target.value })}
									className="h-7 w-14 text-center text-xs"
								/>
								<Button
									size="sm"
									disabled={!free.nombre.trim()}
									onClick={() =>
										void create({
											type: "free",
											name: free.nombre.trim(),
											power: free.fuerza.trim() || null,
											toughness: free.resistencia.trim() || null,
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
