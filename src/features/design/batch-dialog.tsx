import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { Collection } from "@/bindings/Collection";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { scryfallIdOf, usedNumbers } from "./groups";
import { rememberCollection, rememberedCollection } from "./use-draft";

/**
 * **Diseñar el deck**: un borrador para cada carta de Scryfall (o propia
 * vinculada) que aún no tiene diseño, con la colección elegida y el arte de
 * Scryfall de provisional. Rust los hace en orden y los numera; al terminar
 * entran en el deck de una vez (un solo «deshacer» los quita).
 */
export function BatchDialog() {
	const isOpen = useUi((s) => s.dialogo?.tipo === "disenarDeck");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

const withoutDesign = (c: DeckCard) => !c.design && scryfallIdOf(c) !== null;

function Content() {
	const { t, mensaje: message } = useLang();
	const cards = useDeck((s) => s.deck?.cards ?? []);
	const lang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const selection = useUi((s) => s.seleccion);
	const [scope, setScope] = useState<"todo" | "seleccion">(
		selection.length > 1 ? "seleccion" : "todo",
	);
	const [collections, setCollections] = useState<Collection[]>([]);
	const [collection, setCollection] = useState<string>(rememberedCollection() ?? "");
	const [progress, setProgress] = useState<{ hechas: number; total: number } | null>(null);
	const jobId = useRef<number | null>(null);

	useEffect(() => {
		call("collection_list", {})
			.then(setCollections)
			.catch(() => {});
	}, []);

	const chosenCards = useMemo(() => {
		const sel = new Set(selection);
		return cards.filter((c) => withoutDesign(c) && (scope === "todo" || sel.has(c.id)));
	}, [cards, selection, scope]);

	const begin = async () => {
		const deck = useDeck.getState().deck;
		if (!deck || chosenCards.length === 0) return;
		const completed: DeckCard[] = [];
		let failed = 0;
		const col = collection || null;
		rememberCollection(col);
		setProgress({ hechas: 0, total: chosenCards.length });
		try {
			const { jobId: id, fin: end } = await runJob(
				"design://progress",
				"design://done",
				() =>
					call("design_drafts_for_deck", {
						cards: chosenCards,
						used: usedNumbers(deck.cards),
						collection: col,
						lang,
					}),
				(p) => {
					setProgress({ hechas: p.done, total: p.total });
					if (p.card) completed.push(p.card);
					if (p.failed) failed++;
				},
			);
			jobId.current = id;
			const final = await end;
			jobId.current = null;
			// Lo hecho entra de una vez, también si se canceló a medias.
			if (completed.length > 0) {
				const byId = new Map(completed.map((c) => [c.id, c]));
				useDeck.getState().setCartas((cs) => cs.map((c) => byId.get(c.id) ?? c));
			}
			if (final.error && final.error.code !== "Cancelled") toast.error(message(final.error));
			useUi.getState().anunciar(t("{n} borradores hechos", { n: completed.length }));
			if (failed > 0) toast.warning(t("{n} cartas no se pudieron preparar.", { n: failed }));
			// Solo se cierra si sigue abierto este diálogo.
			if (useUi.getState().dialogo?.tipo === "disenarDeck") useUi.getState().abrir(null);
		} catch (e) {
			toast.error(message(e));
			setProgress(null);
		}
	};

	const cancel = () => {
		if (jobId.current !== null) void call("job_cancel", { jobId: jobId.current });
	};

	const running = progress !== null;
	useCloseGuardState({ enCurso: running, sinGuardar: false });
	const none = "__ninguna";
	return (
		<AdaptiveDialog className="sm:max-w-md" ocupado={running} alInterrumpir={cancel}>
			<DialogHeader>
				<DialogTitle>{t("Diseñar el deck")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"Un borrador para cada carta sin diseño: textos de la carta real, el arte de Scryfall de momento y su número por el orden del deck. Luego se revisan una a una.",
					)}
				</DialogDescription>
			</DialogHeader>
			<div className="flex flex-col gap-2.5">
				{selection.length > 1 && (
					<ToggleGroup
						type="single"
						size="sm"
						value={scope}
						onValueChange={(v) => (v === "todo" || v === "seleccion") && setScope(v)}
						disabled={running}
					>
						<ToggleGroupItem value="todo" className="px-3 text-xs">
							{t("Todo el deck")}
						</ToggleGroupItem>
						<ToggleGroupItem value="seleccion" className="px-3 text-xs">
							{t("Solo las seleccionadas")}
						</ToggleGroupItem>
					</ToggleGroup>
				)}
				<Row etiqueta={t("Colección")}>
					<SelectField
						valor={collection || none}
						opciones={[
							{ valor: none, etiqueta: t("Ninguna") },
							...collections.map((c) => ({ valor: c.id, etiqueta: c.name })),
						]}
						onChange={(v) => setCollection(v === none ? "" : v)}
						ancho="w-48"
					/>
				</Row>
				<p className="text-xs text-muted-foreground">
					{chosenCards.length === 0
						? t("No hay cartas sin diseño que se puedan diseñar.")
						: t("{n} cartas sin diseño", { n: chosenCards.length })}
				</p>
				{progress && (
					<div className="flex flex-col gap-1.5">
						<Progress value={(progress.hechas * 100) / Math.max(1, progress.total)} />
						<span className="text-[11px] text-muted-foreground">
							{t("{hechas} de {total}", { hechas: progress.hechas, total: progress.total })}
						</span>
					</div>
				)}
			</div>
			<DialogFooter>
				{running ? (
					<Button size="sm" variant="outline" onClick={cancel}>
						{t("Cancelar")}
					</Button>
				) : (
					<Button size="sm" onClick={begin} disabled={chosenCards.length === 0}>
						{running ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:wand-2" />
						)}
						{t("Hacer los borradores")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
