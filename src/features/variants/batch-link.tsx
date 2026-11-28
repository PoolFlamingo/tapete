import { memo, useCallback, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { CardIdentify } from "@/bindings/CardIdentify";
import type { CardSummary } from "@/bindings/CardSummary";
import type { Confidence } from "@/bindings/Confidence";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField, type SelectOption } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { ScrollRootContext, useVisible } from "@/features/preview/visibility";
import { encodeParams, NEUTRAL_EDITS, searchUrl, thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { EnlargeCards } from "./enlarge-cards";
import { customCardsByImage, isLinked, link } from "./link";

/**
 * **Vincular con Scryfall en bloque.** Rust lee (nombre del fichero y, si se
 * pide, OCR de la carta) y busca cada imagen propia; aquí se revisa lo que ha
 * propuesto y se vinculan de una vez las marcadas. Las exactas y probables
 * vienen marcadas; el resto se corrige en la lista o se deja sin vincular.
 *
 * Con cartas seleccionadas deja elegir entre ellas y todo el deck (de
 * partida, lo que diga quien lo abre: el menú de varias cartas, la
 * selección; el botón del panel, todo el deck salvo que haya varias
 * seleccionadas). Las copias con la misma imagen van juntas (una fila por
 * imagen).
 */
export function BatchLinkDialog() {
	const dialog = useUi((s) => s.dialogo);
	const isOpen = dialog?.tipo === "vincularLote";
	const ids = dialog?.tipo === "vincularLote" ? dialog.ids : undefined;
	const selectionOnly = dialog?.tipo === "vincularLote" && !!dialog.soloSeleccion;
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content ids={ids} soloSeleccion={selectionOnly} />}
		</Dialog>
	);
}

type LinkRow = {
	carta: DeckCard;
	resultado: CardIdentify | null;
	elegida: string | null;
	marcada: boolean;
};

type Phase = "elegir" | "leyendo" | "revisar" | "aplicando";

const NONE = "__ninguna";

const CONFIDENCE: Record<Confidence, { texto: string; clase: string }> = {
	exact: { texto: markForTranslation("Exacta"), clase: "bg-green-600/90 text-white" },
	probable: { texto: markForTranslation("Probable"), clase: "bg-amber-500/90 text-black" },
	none: { texto: markForTranslation("Sin propuesta"), clase: "bg-muted text-muted-foreground" },
};

/** «~45 s», «~3 min». */
function remainingTime(
	seconds: number,
	t: (es: string, v?: Record<string, string | number>) => string,
) {
	if (!Number.isFinite(seconds) || seconds <= 0) return "";
	if (seconds < 60) return t("quedan ~{n} s", { n: Math.max(1, Math.round(seconds)) });
	return t("quedan ~{n} min", { n: Math.round(seconds / 60) });
}

function Content({
	ids,
	soloSeleccion: selectionOnly,
}: {
	ids?: string[];
	soloSeleccion: boolean;
}) {
	const { t, mensaje: message } = useLang();
	const fromDeck = useMemo(() => customCardsByImage(), []);
	const fromSelection = useMemo(() => (ids ? customCardsByImage(ids) : []), [ids]);
	// Solo cuenta la selección si tiene alguna carta propia.
	const hasSelection = fromSelection.length > 0;
	const [inSelection, setInSelection] = useState(hasSelection && selectionOnly);
	const customCards = inSelection ? fromSelection : fromDeck;
	const missing = useMemo(() => customCards.filter((c) => !isLinked(c)), [customCards]);
	const [choice, setScope] = useState<"faltan" | "todas">("faltan");
	// «Solo las que faltan» sin ninguna que falte no tiene sentido.
	const scope = choice === "faltan" && missing.length === 0 ? "todas" : choice;
	const [ocr, setOcr] = useState(true);
	const [phase, setPhase] = useState<Phase>("elegir");
	const [rows, setRows] = useState<LinkRow[]>([]);
	const [progress, setProgress] = useState({ hechas: 0, total: 0 });
	const [filter, setFilter] = useState<"todas" | "revisar">("todas");
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const [enlarged, setEnlarged] = useState<{ blob: string; original: CardSummary | null } | null>(
		null,
	);
	const enlarge = useCallback(
		(blob: string, original: CardSummary | null) => setEnlarged({ blob, original }),
		[],
	);
	const start = useRef(0);
	const jobId = useRef<number | null>(null);
	const stop = useRef(false);

	const chosenCards = scope === "faltan" ? missing : customCards;

	const begin = async () => {
		const byBlob = new Map(chosenCards.map((c) => [c.front?.blob ?? "", c]));
		setRows([]);
		setProgress({ hechas: 0, total: chosenCards.length });
		setPhase("leyendo");
		start.current = performance.now();
		try {
			const { jobId: id, fin: end } = await runJob(
				"identify://progress",
				"identify://done",
				() =>
					call("identify_batch", {
						items: chosenCards.flatMap((c) =>
							c.front ? [{ blob: c.front.blob, hint: c.meta.name || null }] : [],
						),
						ocr,
					}),
				(p) => {
					setProgress({ hechas: p.done, total: p.total });
					const card = byBlob.get(p.blob);
					if (!card) return;
					const r = p.result;
					const sure = r?.confidence === "exact" || r?.confidence === "probable";
					setRows((fs) => [
						...fs,
						{ carta: card, resultado: r, elegida: r?.best ?? null, marcada: !!(sure && r?.best) },
					]);
				},
			);
			jobId.current = id;
			const d = await end;
			if (d.error && d.error.code !== "Cancelled") toast.error(message(d.error));
		} catch (e) {
			toast.error(message(e));
		} finally {
			jobId.current = null;
			setPhase("revisar");
		}
	};

	const cancelReading = () => {
		if (jobId.current !== null) void call("job_cancel", { jobId: jobId.current });
	};

	const toLink = rows.filter((f) => f.marcada && f.elegida);
	const apply = async () => {
		setPhase("aplicando");
		stop.current = false;
		setProgress({ hechas: 0, total: toLink.length });
		let completed = 0;
		try {
			for (const f of toLink) {
				if (stop.current) break;
				if (f.elegida) {
					const c = f.resultado?.candidates.find((x) => x.id === f.elegida);
					await link(f.carta.id, c ?? f.elegida, f.resultado?.pie?.idioma);
				}
				completed++;
				setProgress({ hechas: completed, total: toLink.length });
			}
			useUi.getState().anunciar(t("{n} cartas propias vinculadas", { n: completed }));
			useUi.getState().abrir(null);
		} catch (e) {
			toast.error(message(e));
			setPhase("revisar");
		}
	};

	const change = (blob: string, patch: Partial<LinkRow>) =>
		setRows((fs) => fs.map((f) => (f.carta.front?.blob === blob ? { ...f, ...patch } : f)));

	const countOf = (c: Confidence) => rows.filter((f) => f.resultado?.confidence === c).length;
	const visibleItems = filter === "todas" ? rows : rows.filter((f) => !f.marcada);
	const seconds =
		progress.hechas > 0
			? ((performance.now() - start.current) / 1000 / progress.hechas) *
				(progress.total - progress.hechas)
			: Number.NaN;
	const working = phase === "leyendo" || phase === "aplicando";
	useCloseGuardState({ enCurso: working, sinGuardar: phase === "revisar" && rows.length > 0 });

	return (
		<AdaptiveDialog
			className="flex max-h-[90vh] flex-col sm:max-w-4xl"
			ocupado={working}
			alInterrumpir={() => {
				cancelReading();
				stop.current = true;
			}}
			cambiosSinGuardar={phase === "revisar" && rows.length > 0}
		>
			<DialogHeader>
				<DialogTitle>{t("Vincular en bloque")}</DialogTitle>
				<DialogDescription>
					{inSelection
						? t("{n} imágenes propias distintas entre las cartas seleccionadas.", {
								n: customCards.length,
							})
						: t("{n} imágenes propias distintas en el deck.", { n: customCards.length })}
				</DialogDescription>
			</DialogHeader>

			{phase === "elegir" && (
				<div className="flex flex-col gap-3">
					{hasSelection && (
						<ToggleGroup
							type="single"
							variant="outline"
							size="sm"
							value={inSelection ? "seleccion" : "deck"}
							onValueChange={(v) => v && setInSelection(v === "seleccion")}
							className="self-start"
						>
							<ToggleGroupItem value="deck" className="h-7 px-2.5 text-[11px]">
								{t("Todo el deck ({n})", { n: fromDeck.length })}
							</ToggleGroupItem>
							<ToggleGroupItem value="seleccion" className="h-7 px-2.5 text-[11px]">
								{t("Solo las seleccionadas ({n})", { n: fromSelection.length })}
							</ToggleGroupItem>
						</ToggleGroup>
					)}
					<p className="text-xs font-medium">{t("¿Qué cartas quieres leer?")}</p>
					<div className="grid gap-2 sm:grid-cols-2">
						<Choice
							activa={scope === "faltan"}
							onClick={() => setScope("faltan")}
							titulo={t("Solo las que faltan")}
							detalle={t("{n} sin vincular", { n: missing.length })}
							deshabilitada={missing.length === 0}
						/>
						<Choice
							activa={scope === "todas"}
							onClick={() => setScope("todas")}
							titulo={t("Todas otra vez")}
							detalle={t("{n} imágenes, también las ya vinculadas", { n: customCards.length })}
							deshabilitada={customCards.length === 0}
						/>
					</div>
					<label className="flex items-center gap-2 text-xs">
						<Checkbox checked={ocr} onCheckedChange={(v) => setOcr(v === true)} />
						<Icon icon="lucide:scan-text" className="size-3.5" />
						{t("Leer la carta entera con OCR (más fiable, unos 2 s por carta)")}
					</label>
					<p className="text-[11px] text-muted-foreground">
						{ocr
							? t(
									"Sin OCR solo se usa el nombre del fichero. La primera vez, el OCR descarga sus modelos (unos 12 MB).",
								)
							: t("Sin OCR solo se usa el nombre del fichero: va rápido, pero acierta menos.")}
					</p>
				</div>
			)}

			{(phase === "leyendo" || phase === "aplicando") && (
				<div className="flex flex-col gap-1.5">
					<div className="flex items-center gap-2 text-xs">
						<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-primary" />
						<span className="flex-1">
							{phase === "leyendo"
								? t("Leyendo {h} de {n}", { h: progress.hechas, n: progress.total })
								: t("Vinculando {h} de {n}", { h: progress.hechas, n: progress.total })}
						</span>
						{phase === "leyendo" && (
							<span className="font-mono text-[11px] text-muted-foreground">
								{remainingTime(seconds, t)}
							</span>
						)}
					</div>
					<Progress
						value={progress.total ? (progress.hechas / progress.total) * 100 : 0}
						className="h-1.5"
					/>
				</div>
			)}

			{(phase === "revisar" || (phase === "leyendo" && rows.length > 0)) && (
				<div className="flex flex-wrap items-center gap-2.5 text-[11px]">
					<span className="rounded bg-green-600/15 px-1.5 py-0.5">
						{t("Exactas: {n}", { n: countOf("exact") })}
					</span>
					<span className="rounded bg-amber-500/15 px-1.5 py-0.5">
						{t("Probables: {n}", { n: countOf("probable") })}
					</span>
					<span className="rounded bg-muted px-1.5 py-0.5">
						{t("Sin propuesta: {n}", {
							n: countOf("none") + rows.filter((f) => !f.resultado).length,
						})}
					</span>
					<ToggleGroup
						type="single"
						variant="outline"
						size="sm"
						className="ml-auto"
						value={filter}
						onValueChange={(v) => (v === "todas" || v === "revisar") && setFilter(v)}
					>
						<ToggleGroupItem value="todas" className="h-6 px-2 text-[11px]">
							{t("Todas")}
						</ToggleGroupItem>
						<ToggleGroupItem value="revisar" className="h-6 px-2 text-[11px]">
							{t("Sin marcar")}
						</ToggleGroupItem>
					</ToggleGroup>
				</div>
			)}

			{phase !== "elegir" && (
				<DialogCuerpo className="min-h-48 flex-1" onViewportChange={setViewport}>
					<ScrollRootContext.Provider value={viewport}>
						<div className="flex flex-col divide-y">
							{visibleItems.map((f) => (
								<LinkRowItem
									key={f.carta.front?.blob ?? f.carta.id}
									fila={f}
									bloqueada={phase === "aplicando"}
									onAmpliar={enlarge}
									onCambiar={(c) => f.carta.front && change(f.carta.front.blob, c)}
								/>
							))}
						</div>
					</ScrollRootContext.Provider>
				</DialogCuerpo>
			)}

			<DialogFooter className="items-center">
				{phase === "elegir" && (
					<Button size="sm" onClick={begin} disabled={chosenCards.length === 0}>
						<Icon icon="lucide:scan-text" />
						{t("Empezar ({n})", { n: chosenCards.length })}
					</Button>
				)}
				{phase === "leyendo" && (
					<Button size="sm" variant="outline" onClick={cancelReading}>
						<Icon icon="lucide:x" />
						{t("Parar y revisar lo leído")}
					</Button>
				)}
				{phase === "revisar" && (
					<Button size="sm" onClick={apply} disabled={toLink.length === 0}>
						<Icon icon="lucide:link-2" />
						{t("Vincular {n}", { n: toLink.length })}
					</Button>
				)}
				{phase === "aplicando" && (
					<Button size="sm" variant="outline" onClick={() => (stop.current = true)}>
						<Icon icon="lucide:x" />
						{t("Parar")}
					</Button>
				)}
			</DialogFooter>
			<EnlargeCards
				blob={enlarged?.blob ?? null}
				original={enlarged?.original ?? null}
				onCerrar={() => setEnlarged(null)}
			/>
		</AdaptiveDialog>
	);
}

function Choice({
	activa: active,
	onClick,
	titulo: title,
	detalle: detail,
	deshabilitada: isDisabled,
}: {
	activa: boolean;
	onClick: () => void;
	titulo: string;
	detalle: string;
	deshabilitada?: boolean;
}) {
	return (
		<button
			type="button"
			onClick={onClick}
			disabled={isDisabled}
			aria-pressed={active}
			className={cn(
				"flex flex-col items-stretch gap-0.5 rounded-lg border p-2.5 text-left transition-colors hover:bg-accent disabled:pointer-events-none disabled:opacity-50",
				active && "border-primary bg-primary/10",
			)}
		>
			<span className="text-xs font-medium">{title}</span>
			<span className="text-[11px] text-muted-foreground">{detail}</span>
		</button>
	);
}

const LinkRowItem = memo(function LinkRowItem({
	fila: row,
	bloqueada: blocked,
	onAmpliar: onEnlarge,
	onCambiar: onUpdate,
}: {
	fila: LinkRow;
	bloqueada: boolean;
	onAmpliar: (blob: string, original: CardSummary | null) => void;
	onCambiar: (c: Partial<LinkRow>) => void;
}) {
	const { t } = useLang();
	const settings = useDeck((s) => s.deck?.settings);
	const [el, setEl] = useState<HTMLDivElement | null>(null);
	const visible = useVisible(el);
	const { carta: card, resultado: r } = row;
	const confidence = r?.confidence ?? "none";
	const chosen = r?.candidates.find((c) => c.id === row.elegida) ?? null;
	const options: SelectOption<string>[] = [
		{ valor: NONE, etiqueta: t("No vincular") },
		...(r?.candidates ?? []).map((c) => ({
			valor: c.id,
			etiqueta: `${c.printedName ?? c.name} · ${c.set.toUpperCase()} ${c.collectorNumber}${c.lang !== "en" ? ` · ${c.lang}` : ""}`,
		})),
	];
	const readText = [card.meta.name, ...(r?.lines ?? [])].filter(Boolean).join(" · ");
	const enlarge = () => card.front && onEnlarge(card.front.blob, chosen);
	const thumbnail =
		"h-14 w-10 shrink-0 cursor-zoom-in overflow-hidden rounded-[3px] bg-muted outline-none transition hover:ring-2 hover:ring-primary/60 focus-visible:ring-2 focus-visible:ring-ring";

	return (
		<div ref={setEl} className="flex items-center gap-2.5 py-1.5">
			<Checkbox
				checked={row.marcada}
				disabled={blocked || !row.elegida}
				onCheckedChange={(v) => onUpdate({ marcada: v === true })}
				aria-label={t("Vincular esta")}
			/>
			<button type="button" className={thumbnail} onClick={enlarge} aria-label={t("Ver en grande")}>
				{visible && card.front && settings && (
					<img
						src={thumbnailUrl(
							card.front.blob,
							encodeParams(settings, NEUTRAL_EDITS, false, 0),
							146,
						)}
						alt=""
						loading="lazy"
						className="size-full object-cover"
					/>
				)}
			</button>
			<div className="min-w-0 flex-1">
				<div className="truncate text-[11px] text-muted-foreground">{readText || "—"}</div>
				<div className="mt-1 flex items-center gap-1.5">
					<SelectField
						valor={row.elegida ?? NONE}
						opciones={options}
						onChange={(v) =>
							onUpdate(
								v === NONE ? { elegida: null, marcada: false } : { elegida: v, marcada: true },
							)
						}
						ancho="w-full max-w-md"
						ariaLabel={t("Carta de Scryfall")}
					/>
					<span
						className={cn(
							"shrink-0 rounded-[3px] px-1.5 py-0.5 text-[10px] font-semibold",
							CONFIDENCE[confidence].clase,
						)}
					>
						{t(CONFIDENCE[confidence].texto)}
					</span>
				</div>
			</div>
			<button type="button" className={thumbnail} onClick={enlarge} aria-label={t("Ver en grande")}>
				{visible && chosen?.thumb && (
					<img
						src={searchUrl(chosen.thumb)}
						alt=""
						loading="lazy"
						className="size-full object-cover"
					/>
				)}
			</button>
		</div>
	);
});
