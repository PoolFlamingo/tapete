import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { cardById } from "@/features/preview/card-actions";
import { ScrollRootContext } from "@/features/preview/visibility";
import { encodeParams, NEUTRAL_EDITS, thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { CardGrid } from "./card-grid";
import { changesCard, isLinked, link, unlink } from "./link";

/**
 * “Link with Scryfall”: say which real card a custom image is. It is searched by name (by default,
 * the file's) or the whole card is read with OCR.
 */
export function LinkDialog() {
	const dialog = useUi((s) => s.dialogo);
	const id = dialog?.tipo === "vincular" ? dialog.id : null;
	const card = id ? cardById(id) : undefined;
	return (
		<Dialog open={!!card} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{card && <Content carta={card} />}
		</Dialog>
	);
}

function Content({ carta: card }: { carta: DeckCard }) {
	const { t, mensaje: message } = useLang();
	const settings = useDeck((s) => s.deck?.settings);
	const linked = isLinked(card);
	const [q, setQ] = useState(card.meta.name);
	const [results, setResults] = useState<CardSummary[] | null>(null);
	const [readText, setReadText] = useState<string[]>([]);
	// The image language read from the footer with OCR (“NEO • SP” → es).
	const [footerLanguage, setFooterLanguage] = useState<string | null>(null);
	const [chosen, setChosen] = useState<CardSummary | null>(null);
	const [busy, setBusy] = useState<"buscar" | "ocr" | "vincular" | null>(null);
	const [ocrReady, setOcrReady] = useState(true);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);

	useEffect(() => {
		call("ocr_ready", {})
			.then(setOcrReady)
			.catch(() => setOcrReady(false));
	}, []);

	const identify = async (text: string, ocr: boolean) => {
		if (!card.front) return;
		setBusy(ocr ? "ocr" : "buscar");
		try {
			const r = await call("card_identify", { blob: card.front.blob, hint: text || null, ocr });
			setResults(r.candidates);
			if (ocr) {
				setReadText(r.lines);
				setFooterLanguage(r.pie?.idioma ?? null);
				setOcrReady(true);
			}
			setChosen(r.candidates.find((c) => c.id === r.best) ?? r.candidates[0] ?? null);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(null);
		}
	};

	// On open, a first search with whatever name it has.
	useEffect(() => {
		if (card.meta.name.trim().length >= 3) void identify(card.meta.name, false);
		// Only on open.
	}, []);

	/** Links with the chosen one (or with the one passed: the double click). */
	const accept = async (c: CardSummary | null = chosen) => {
		if (!c || busy !== null) return;
		setBusy("vincular");
		try {
			const withoutDesign = !!card.design && changesCard(card, c);
			const name = await link(card.id, c, footerLanguage);
			useUi
				.getState()
				.anunciar(
					withoutDesign
						? t("Linked to {carta}. Its previous design was removed.", { carta: name })
						: t("Linked to {carta}", { carta: name }),
				);
			useUi.getState().abrir(null);
		} catch (e) {
			toast.error(message(e));
			setBusy(null);
		}
	};

	const image =
		card.front && settings
			? thumbnailUrl(card.front.blob, encodeParams(settings, NEUTRAL_EDITS, false, 0), 488)
			: null;

	return (
		<AdaptiveDialog className="flex max-h-[88vh] flex-col sm:max-w-5xl" ocupado={busy !== null}>
			<DialogHeader>
				<DialogTitle>{t("Link to a card")}</DialogTitle>
				<DialogDescription>
					{t(
						"Tell the app which real card this custom image is: the image stays the same, but the card counts in the stats and the card info. It applies to every copy with the same image.",
					)}
				</DialogDescription>
			</DialogHeader>
			<div className="flex min-h-0 flex-1 flex-col gap-4 sm:flex-row">
				{/* On mobile the custom image and the OCR go in a row at the top; from tablet up, in a column. */}
				<div className="flex shrink-0 gap-2.5 sm:w-52 sm:flex-col sm:gap-2">
					<div className="aspect-[63/88] w-20 shrink-0 overflow-hidden rounded-carta bg-muted sm:w-full">
						{image && <img src={image} alt="" className="size-full object-cover" />}
					</div>
					<div className="flex min-w-0 flex-1 flex-col gap-2">
						<Button
							size="sm"
							variant="outline"
							onClick={() => identify(q, true)}
							disabled={busy !== null || !card.front}
						>
							{busy === "ocr" ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:scan-text" />
							)}
							{t("Detect with OCR")}
						</Button>
						{!ocrReady && (
							<p className="text-[10px] leading-snug text-muted-foreground">
								{t(
									"The first time, the OCR models are downloaded (about 12 MB). After that it works offline.",
								)}
							</p>
						)}
						{readText.length > 0 && (
							<div className="text-[11px]">
								<div className="font-medium">{t("Read on the card:")}</div>
								{readText.map((l) => (
									<button
										key={l}
										type="button"
										className="block w-full truncate text-left text-muted-foreground hover:text-foreground"
										onClick={() => {
											setQ(l);
											void identify(l, false);
										}}
									>
										«{l}»
									</button>
								))}
							</div>
						)}
					</div>
				</div>
				<div className="flex min-w-0 flex-1 flex-col gap-2.5">
					<div className="flex gap-1.5" data-filtro="">
						<div className="relative flex-1">
							<Icon
								icon="lucide:search"
								className="pointer-events-none absolute top-2 left-2 size-4 text-muted-foreground"
							/>
							<Input
								value={q}
								onChange={(e) => setQ(e.target.value)}
								onKeyDown={(e) => e.key === "Enter" && void identify(q, false)}
								placeholder={t("Card name (any language)…")}
								className="h-8 pl-8 text-xs"
							/>
						</div>
						<Button
							size="sm"
							onClick={() => identify(q, false)}
							disabled={busy !== null || q.trim().length < 3}
						>
							{busy === "buscar" ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:search" />
							)}
							{t("Search")}
						</Button>
					</div>
					<DialogCuerpo className="min-h-64 flex-1" onViewportChange={setViewport}>
						<ScrollRootContext.Provider value={viewport}>
							{results === null ? (
								<p className="py-16 text-center text-xs text-muted-foreground">
									{t("Search by name or click “Detect with OCR”.")}
								</p>
							) : results.length === 0 ? (
								<p className="py-16 text-center text-xs text-muted-foreground">
									{t("No results.")}
								</p>
							) : (
								<CardGrid
									cartas={results}
									elegidas={new Set(chosen ? [chosen.id] : [])}
									onElegir={(c) => setChosen(c)}
									onDoble={(c) => {
										// Double click = choose it and link.
										setChosen(c);
										void accept(c);
									}}
								/>
							)}
						</ScrollRootContext.Provider>
					</DialogCuerpo>
				</div>
			</div>
			<DialogFooter className="items-center sm:justify-between">
				{linked ? (
					<Button
						size="sm"
						variant="ghost"
						onClick={() => {
							unlink(card.id);
							useUi.getState().abrir(null);
						}}
					>
						<Icon icon="lucide:link-2-off" />
						{t("Remove the link")}
					</Button>
				) : (
					<span className="hidden sm:block" />
				)}
				<Button size="sm" onClick={() => accept()} disabled={!chosen || busy !== null}>
					{busy === "vincular" ? (
						<Icon icon="lucide:loader-2" className="animate-spin" />
					) : (
						<Icon icon="lucide:link-2" />
					)}
					<span className="truncate">
						{chosen
							? t("Link to {carta}", { carta: chosen.printedName ?? chosen.name })
							: t("Link")}
					</span>
				</Button>
			</DialogFooter>
		</AdaptiveDialog>
	);
}
