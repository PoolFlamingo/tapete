import { useMemo, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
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
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { type TableDialog, useScreen } from "../screen";

type PileKind = "arriba" | "abajo" | "cementerio" | "exilio";

/**
 * **Mirar, escrutar y vigilar** (`capturas/pablo/15`): las cartas que se
 * miran (las que Rust ha enseñado al jugador) se reparten entre arriba (en
 * orden), abajo, cementerio y exilio, y se confirma con `Ordenar`. Cerrar sin
 * confirmar las deja donde estaban (y se olvidan).
 */
export function LookDialog({ d }: { d: Extract<TableDialog, { tipo: "mirar" }> }) {
	const { t } = useLang();
	const library = useTable((s) => s.zonas[`${d.de}:biblioteca`]);
	const cards = useTable((s) => s.cartas);
	// Las miradas, en su orden en la biblioteca (de arriba abajo).
	const lookedAt = useMemo(
		() =>
			(library?.visibles ?? [])
				.filter(([, id]) => cards[id]?.mirada)
				.sort(([a], [b]) => a - b)
				.map(([, id]) => id),
		[library, cards],
	);
	const [assignment, setAssignment] = useState<Record<CardId, PileKind>>({});
	const [order, setOrder] = useState<CardId[] | null>(null);
	const list = order ?? (d.desde === "abajo" ? [...lookedAt].reverse() : lookedAt);
	const locate = (id: CardId): PileKind =>
		assignment[id] ?? (d.desde === "abajo" ? "abajo" : "arriba");
	const close = () => {
		useScreen.getState().abrir(null);
		void perform({ que: "dejarDeMirar", de: d.de });
	};
	const confirm = () => {
		const from = (p: PileKind) => list.filter((id) => locate(id) === p);
		useScreen.getState().abrir(null);
		void perform({
			que: "ordenar",
			de: d.de,
			arriba: from("arriba"),
			abajo: from("abajo"),
			cementerio: from("cementerio"),
			exilio: from("exilio"),
		});
	};
	const moveUp = (i: number, delta: number) => {
		const v = [...list];
		const j = i + delta;
		if (j < 0 || j >= v.length) return;
		[v[i], v[j]] = [v[j] as CardId, v[i] as CardId];
		setOrder(v);
	};
	const options: { pila: PileKind; icono: React.ReactNode; nombre: string }[] = [
		{
			pila: "arriba",
			icono: <Icon icon="lucide:arrow-up" className="size-3.5" />,
			nombre: t("Arriba"),
		},
		{
			pila: "abajo",
			icono: <Icon icon="lucide:arrow-down" className="size-3.5" />,
			nombre: t("Abajo"),
		},
		{
			pila: "cementerio",
			icono: <Icon icon="game-icons:tombstone" className="size-3.5" />,
			nombre: t("Cementerio"),
		},
		{
			pila: "exilio",
			icono: <Icon icon="lucide:trash-2" className="size-3.5" />,
			nombre: t("Exilio"),
		},
	];
	const title =
		d.modo === "escrutar" ? t("Escrutar") : d.modo === "vigilar" ? t("Vigilar") : t("Mirar");
	const allowed =
		d.modo === "escrutar"
			? options.filter((o) => o.pila === "arriba" || o.pila === "abajo")
			: d.modo === "vigilar"
				? options.filter((o) => o.pila === "arriba" || o.pila === "cementerio")
				: options;
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-3xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{title}</DialogTitle>
					<DialogDescription>
						{t("Las que vayan arriba quedan en este orden (la primera, la de arriba del todo).")}
					</DialogDescription>
				</DialogHeader>
				<ScrollArea viewportClassName="max-h-[60vh]">
					<div className="flex flex-wrap gap-2.5 p-1">
						{list.map((id, i) => {
							const c = cards[id];
							if (!c) return null;
							return (
								<div key={id} className="flex w-36 flex-col gap-1">
									<div
										className={cn(
											"h-[200px] overflow-hidden rounded-carta",
											locate(id) !== "arriba" && "opacity-60",
										)}
										{...enlargeHandlers(id)}
									>
										<CardImage
											imagen={visibleFace(c, true)}
											ancho={244}
											nombre={c.origen?.nombre}
										/>
									</div>
									<div className="flex justify-center gap-1">
										<Button
											size="icon-sm"
											variant="ghost"
											onClick={() => moveUp(i, -1)}
											aria-label={t("Antes")}
										>
											<Icon icon="lucide:chevron-up" className="size-3.5" />
										</Button>
										<Button
											size="icon-sm"
											variant="ghost"
											onClick={() => moveUp(i, 1)}
											aria-label={t("Después")}
										>
											<Icon icon="lucide:chevron-down" className="size-3.5" />
										</Button>
									</div>
									<div className="grid grid-cols-2 gap-1">
										{allowed.map((o) => (
											<Button
												key={o.pila}
												size="sm"
												variant={locate(id) === o.pila ? "default" : "outline"}
												className="h-6 px-1 text-[10px]"
												onClick={() => setAssignment({ ...assignment, [id]: o.pila })}
											>
												{o.icono}
												{o.nombre}
											</Button>
										))}
									</div>
								</div>
							);
						})}
						{list.length === 0 && (
							<p className="p-4 text-xs text-muted-foreground">
								{t("No queda ninguna carta ahí.")}
							</p>
						)}
					</div>
				</ScrollArea>
				<DialogFooter>
					<Button variant="outline" onClick={close}>
						{t("Dejarlas como están")}
					</Button>
					<Button onClick={confirm} disabled={list.length === 0}>
						{t("Confirmar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
