import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { DeckCard } from "@/bindings/DeckCard";
import type { SuggestedToken } from "@/bindings/SuggestedToken";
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
import { ScrollRootContext } from "@/features/preview/visibility";
import { CardGrid } from "@/features/variants/card-grid";
import { fetchCard } from "@/features/variants/fetch-card";
import { insertCards } from "@/lib/deck-ops";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";

/**
 * **Detectar fichas** en el deck que ya hay: las que crean sus cartas (de
 * Scryfall o propias vinculadas) y que no tiene. Rust las busca; aquí se
 * revisan (todas marcadas de partida) y se añaden al final las elegidas.
 */
export function TokensDialog() {
	const { t, mensaje: message } = useLang();
	const isOpen = useUi((s) => s.dialogo?.tipo === "fichas");
	const [proposals, setProposals] = useState<SuggestedToken[] | null>(null);
	const [chosen, setChosen] = useState<Set<string>>(new Set());
	const [adding, setAdding] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const close = () => useUi.getState().abrir(null);

	useEffect(() => {
		if (!isOpen) return;
		setProposals(null);
		const cards = useDeck.getState().deck?.cards ?? [];
		call("deck_tokens_detect", { cards })
			.then((p) => {
				setProposals(p);
				setChosen(new Set(p.map((x) => x.carta.id)));
			})
			.catch((e) => {
				toast.error(message(e));
				close();
			});
	}, [isOpen, message]);

	const addCards = async () => {
		const choose = (proposals ?? []).filter((p) => chosen.has(p.carta.id));
		if (choose.length === 0) return;
		setAdding(true);
		try {
			const fresh: DeckCard[] = [];
			for (const p of choose) fresh.push(await fetchCard(p.carta));
			useDeck.getState().setCartas((cs) => insertCards(cs, fresh));
			useUi.getState().anunciar(t("{n} fichas añadidas", { n: fresh.length }));
			close();
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(false);
		}
	};

	const toggle = (id: string) =>
		setChosen((s) => {
			const n = new Set(s);
			if (n.has(id)) n.delete(id);
			else n.add(id);
			return n;
		});

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && !adding && close()}>
			<AdaptiveDialog className="sm:max-w-3xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Detectar fichas")}</DialogTitle>
					<DialogDescription>
						{t(
							"Las fichas que crean las cartas del deck (también las propias vinculadas) y que aún no tiene. Desmarca las que no quieras.",
						)}
					</DialogDescription>
				</DialogHeader>
				<DialogCuerpo className="min-h-64" onViewportChange={setViewport}>
					<ScrollRootContext.Provider value={viewport}>
						{proposals === null ? (
							<p className="flex items-center justify-center gap-2 py-16 text-xs text-muted-foreground">
								<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
								{t("Buscando las fichas…")}
							</p>
						) : proposals.length === 0 ? (
							<p className="py-16 text-center text-xs text-muted-foreground">
								{t("No falta ninguna ficha.")}
							</p>
						) : (
							<div className="flex flex-col gap-2.5">
								<CardGrid
									cartas={proposals.map((p) => p.carta)}
									elegidas={chosen}
									onElegir={(c) => toggle(c.id)}
								/>
								<ul className="flex flex-col gap-0.5 px-1.5 text-[11px] text-muted-foreground">
									{proposals.map((p) => (
										<li key={p.carta.id} className="truncate">
											{t("{ficha}: la crea {carta}", {
												ficha: p.carta.typeLine ?? p.carta.name,
												carta: p.creadaPor,
											})}
										</li>
									))}
								</ul>
							</div>
						)}
					</ScrollRootContext.Provider>
				</DialogCuerpo>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={close} disabled={adding}>
						{t("Cancelar")}
					</Button>
					<Button size="sm" onClick={addCards} disabled={adding || chosen.size === 0}>
						{adding ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:plus" />
						)}
						{t("Añadir {n} fichas", { n: chosen.size })}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
