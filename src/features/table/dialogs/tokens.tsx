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

/** Las fichas rápidas (`capturas/playgroup/75`): se buscan en Scryfall por su nombre. */
const QUICK_TOKENS = ["Treasure", "Food", "Clue", "Blood", "Map", "Powerstone"];
/** Las de ayuda: mazmorras, bendición, día y noche, el Anillo… */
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
 * **Crear ficha**: las de la sección de fichas del deck, las rápidas, las de
 * ayuda, cualquiera de Scryfall (o una carta de verdad para copiarla) y una
 * libre. Cantidad y «como un montón».
 */
export function TokensDialog({ para: initialRecipient }: { para?: PlayerId }) {
	const { t, mensaje: errorMessage } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const players = useTable((s) => s.jugadores);
	// Para quién (Beast Within, Forbidden Orchard…): de fábrica, el del campo donde se abrió.
	const [recipient, setRecipient] = useState<PlayerId>(initialRecipient ?? me);
	const fromDeck = useTable((s) => s.jugadores[me]?.fichas ?? NONE);
	const [amount, setAmount] = useState(1);
	const [asPile, setAsPile] = useState(false);
	const [q, setQ] = useState("");
	const [onlyTokens, setOnlyTokens] = useState(true);
	const [results, setResults] = useState<CardSummary[]>([]);
	const [noResults, setNoResults] = useState(false);
	const [busy, setBusy] = useState(false);
	const [free, setFree] = useState({ nombre: "", fuerza: "1", resistencia: "1" });
	const close = () => useScreen.getState().abrir(null);

	const create = async (from: TokenSource) => {
		// Las del deck son las de quien juega: para otro, van como carta.
		const origin =
			from.tipo === "delDeck" && recipient !== me && fromDeck[from.indice]
				? ({ tipo: "carta", origen: fromDeck[from.indice] } as TokenSource)
				: from;
		const ok = await performFor(recipient, {
			que: "crearFicha",
			de: origin,
			cantidad: amount,
			monton: asPile,
			pos: null,
		});
		if (ok) close();
	};
	/** Busca en Scryfall; `siFalla` se llama en vez de avisar si no hay conexión. */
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
			await create({ tipo: "carta", origen: origin });
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setBusy(false);
		}
	};

	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-3xl" cambiosSinGuardar={false} ocupado={busy}>
				<DialogHeader>
					<DialogTitle>{t("Crear ficha")}</DialogTitle>
					<DialogDescription>
						{recipient === me
							? t("Sale en tu campo. Pulsa la que quieras crear.")
							: t("Sale en el campo de {quien}. Pulsa la que quieras crear.", {
									quien: players[recipient]?.nombre ?? "",
								})}
					</DialogDescription>
				</DialogHeader>
				<div className="flex items-center gap-2.5 text-xs">
					<span>{t("Cantidad")}</span>
					<NumberField
						valor={amount}
						onChange={(v) => setAmount(v ?? 1)}
						min={1}
						max={asPile ? 1000 : 100}
						paso={1}
						ariaLabel={t("Cantidad")}
					/>
					<label className="flex items-center gap-1.5">
						<Switch checked={asPile} onCheckedChange={setAsPile} />
						{t("Como un montón")}
					</label>
					{Object.keys(players).length > 1 && (
						<div className="ml-auto flex items-center gap-1.5">
							<span>{t("Para")}</span>
							<SelectField
								valor={String(recipient)}
								opciones={Object.values(players).map((j) => ({
									valor: String(j.id),
									etiqueta: j.id === me ? `${j.nombre} (${t("tú")})` : j.nombre,
								}))}
								onChange={(v) => setRecipient(Number(v))}
								ariaLabel={t("Para")}
							/>
						</div>
					)}
				</div>
				<ScrollArea viewportClassName="max-h-[60vh]">
					<div className="flex flex-col gap-2.5 p-1">
						{fromDeck.length > 0 && (
							<section className="flex flex-col gap-1.5">
								<h4 className="text-xs font-semibold">{t("Las de tu deck")}</h4>
								<div className="flex flex-wrap gap-2.5">
									{fromDeck.map((f, i) => (
										<button
											// Las variantes de una ficha comparten nombre.
											key={`${f.nombre}-${i}`}
											type="button"
											onClick={() => void create({ tipo: "delDeck", indice: i })}
											className="h-[140px] w-[100px] overflow-hidden rounded-carta hover:ring-2 hover:ring-primary"
										>
											<CardImage imagen={f.caras[0] ?? f.dorso} ancho={244} nombre={f.nombre} />
										</button>
									))}
								</div>
							</section>
						)}
						<section className="flex flex-col gap-1.5">
							<h4 className="text-xs font-semibold">{t("Rápidas y de ayuda")}</h4>
							<div className="flex flex-wrap gap-1.5">
								{[...QUICK_TOKENS, ...HELP].map((n) => (
									<Button
										key={n}
										size="sm"
										variant="outline"
										className="h-7 text-[11px]"
										onClick={() => {
											setQ(n);
											// Sin Scryfall, la rápida sale igual: genérica, con su nombre.
											void search(`!"${n}"`, false, () => {
												toast.info(t("Sin conexión: la ficha sale sin imagen."));
												void create({
													tipo: "libre",
													nombre: n,
													fuerza: null,
													resistencia: null,
													colores: [],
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
							<h4 className="text-xs font-semibold">{t("Buscar en Scryfall")}</h4>
							<div className="flex items-center gap-2.5">
								<Input
									value={q}
									onChange={(e) => setQ(e.target.value)}
									onKeyDown={(e) => e.key === "Enter" && void search(q, onlyTokens)}
									placeholder={t("Nombre de la ficha o de una carta para copiarla…")}
									className="h-7 text-xs"
								/>
								<label className="flex shrink-0 items-center gap-1.5 text-xs">
									<Switch checked={onlyTokens} onCheckedChange={setOnlyTokens} />
									{t("Solo fichas")}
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
									{t(
										"Scryfall no ha encontrado nada. Prueba con el nombre de la ficha, como «Beast».",
									)}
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
							<h4 className="text-xs font-semibold">{t("Una libre")}</h4>
							<div className="flex items-center gap-2.5">
								<Input
									value={free.nombre}
									onChange={(e) => setFree({ ...free, nombre: e.target.value })}
									placeholder={t("Nombre")}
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
											tipo: "libre",
											nombre: free.nombre.trim(),
											fuerza: free.fuerza.trim() || null,
											resistencia: free.resistencia.trim() || null,
											colores: [],
										})
									}
								>
									{t("Crear")}
								</Button>
							</div>
						</section>
					</div>
				</ScrollArea>
			</AdaptiveDialog>
		</Dialog>
	);
}
