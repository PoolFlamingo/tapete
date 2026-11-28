import type { EleccionPasar } from "@/bindings/EleccionPasar";
import type { ResolucionPasar } from "@/bindings/ResolucionPasar";
import type { ReviewedDeck } from "@/bindings/ReviewedDeck";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { type Choice, formatBytes, optionsFor } from "./logic";

/**
 * **The deck offer**, to choose what is received of each one: with proxies, only the original cards
 * or no, and —if it is already here— what to do with the existing one. Used by “Receive” (what
 * another device sends) and by importing a `.pbdeck`. It only paints and reports what was chosen
 * (`logic.ts` decides).
 */
export function DeckOffer({
	oferta: offer,
	elegidos: chosen,
	onCambio: onUpdate,
}: {
	oferta: ReviewedDeck[];
	elegidos: Choice[];
	onCambio: (i: number, e: Choice) => void;
}) {
	return (
		<ul className="flex flex-col gap-2.5 p-1">
			{offer.map((d, i) => (
				<li key={i}>
					<DeckTile
						deck={d}
						elegido={chosen[i] ?? { eleccion: "conProxies", resolucion: null }}
						onCambio={(e) => onUpdate(i, e)}
					/>
				</li>
			))}
		</ul>
	);
}

function DeckTile({
	deck,
	elegido: chosen,
	onCambio: onUpdate,
}: {
	deck: ReviewedDeck;
	elegido: Choice;
	onCambio: (e: Choice) => void;
}) {
	const { t, lang } = useLang();
	const mobile = useFormFactor().tamano === "movil";
	const d = deck.deck;
	const accepts = chosen.eleccion !== "no";
	const optionName = (o: EleccionPasar) =>
		o === "conProxies"
			? d.proxies
				? t("With proxies ({peso})", {
						peso: `${d.optimizado ? "≈ " : ""}${formatBytes(d.tamano, lang)}`,
					})
				: t("Receive it ({peso})", { peso: formatBytes(d.tamano, lang) })
			: o === "soloOriginales"
				? t("Original cards only ({peso})", { peso: formatBytes(d.tamanoOriginales, lang) })
				: t("No");
	return (
		<div className={cn("rounded-xl border p-2.5", !accepts && "opacity-70")}>
			<div className="flex gap-2.5">
				{d.portada ? (
					<img
						src={`data:image/jpeg;base64,${d.portada}`}
						alt=""
						className="h-14 w-10 shrink-0 rounded-[4px] object-cover"
					/>
				) : (
					<div className="flex h-14 w-10 shrink-0 items-center justify-center rounded-[4px] bg-muted text-muted-foreground">
						<Icon icon="lucide:layers" className="size-4" />
					</div>
				)}
				<div className="min-w-0 flex-1">
					<div className="truncate text-sm font-medium">{d.nombre}</div>
					<div className="text-muted-foreground">
						{t("{n} cards", { n: d.cartas })}
						{d.proxies ? ` · ${t("with proxies")}` : ""}
					</div>
				</div>
			</div>
			<ToggleGroup
				type="single"
				variant="outline"
				size="sm"
				value={chosen.eleccion}
				onValueChange={(v) => v && onUpdate({ ...chosen, eleccion: v as EleccionPasar })}
				className={cn("mt-2 w-full", mobile ? "flex-col" : "flex-wrap")}
				aria-label={t("What to do with this deck")}
			>
				{optionsFor(deck).map((o) => (
					<ToggleGroupItem
						key={o}
						value={o}
						className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
					>
						{optionName(o)}
					</ToggleGroupItem>
				))}
			</ToggleGroup>
			{deck.conflicto && accepts && (
				<ConflictChoice
					deck={deck}
					resolucion={chosen.resolucion}
					onCambio={(r) => onUpdate({ ...chosen, resolucion: r })}
					onCancelar={() => onUpdate({ eleccion: "no", resolucion: null })}
				/>
			)}
		</div>
	);
}

/** “You already have this deck”: which one is more recent and what to do with the one here. */
function ConflictChoice({
	deck,
	resolucion: resolution,
	onCambio: onUpdate,
	onCancelar: onCancel,
}: {
	deck: ReviewedDeck;
	resolucion: ResolucionPasar | null;
	onCambio: (r: ResolucionPasar) => void;
	/** “Cancel”: this deck is not received. */
	onCancelar: () => void;
}) {
	const { t, lang } = useLang();
	const mobile = useFormFactor().tamano === "movil";
	const c = deck.conflicto;
	if (!c) return null;
	const formatDate = (ms: number) =>
		new Intl.DateTimeFormat(lang, { dateStyle: "medium", timeStyle: "short" }).format(new Date(ms));
	const who =
		c.masReciente === "aqui"
			? t("The one here is more recent.")
			: c.masReciente === "llega"
				? t("The incoming one is more recent.")
				: c.masReciente === "igual"
					? t("It's the same version.")
					: "";
	return (
		<div className="mt-2 flex flex-col gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/10 p-2">
			<div className="flex items-start gap-1.5">
				<Icon icon="lucide:triangle-alert" className="mt-0.5 size-3.5 shrink-0 text-amber-500" />
				<div>
					<div className="font-medium">
						{t("You already have this deck: “{nombre}”.", { nombre: c.nombre })}
					</div>
					<div className="text-muted-foreground">
						{t("Last changed on {fecha}.", { fecha: formatDate(c.actualizado) })} {who}
					</div>
				</div>
			</div>
			<ToggleGroup
				type="single"
				variant="outline"
				size="sm"
				value={resolution ?? ""}
				onValueChange={(v) => {
					if (v === "cancelar") onCancel();
					else if (v) onUpdate(v as ResolucionPasar);
				}}
				className={cn("w-full", mobile ? "flex-col" : "flex-wrap")}
				aria-label={t("What to do with the one here")}
			>
				<ToggleGroupItem
					value="reemplazar"
					className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
				>
					{t("Replace the one here")}
				</ToggleGroupItem>
				<ToggleGroupItem
					value="guardarLosDos"
					className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
				>
					{t("Keep both")}
				</ToggleGroupItem>
				<ToggleGroupItem
					value="cancelar"
					className={cn("h-auto min-h-7 justify-start px-2 py-1 text-xs", mobile && "w-full")}
				>
					{t("Cancel")}
				</ToggleGroupItem>
			</ToggleGroup>
			{resolution === "reemplazar" && (
				<p className="text-[11px] leading-snug text-muted-foreground">
					{t(
						"Your deck stays with its tags, favorite, notes, language and games; it takes the cards, the play lists and the cover from the incoming one.",
					)}
				</p>
			)}
			{resolution === "reemplazar" && deck.deck.optimizado && (
				<p className="text-[11px] leading-snug text-amber-500">
					{t(
						"This deck arrives compressed: if you replace yours, you may lose its original images. To keep them, choose “Keep both” or ask for it in “Original quality”.",
					)}
				</p>
			)}
			{!resolution && (
				<p className="text-[11px] leading-snug text-muted-foreground">
					{t("Choose an option, or “No” to skip it.")}
				</p>
			)}
		</div>
	);
}
