import { useEffect, useMemo } from "react";
import type { Arrow } from "@/bindings/Arrow";
import type { Endpoint } from "@/bindings/Endpoint";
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
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cn } from "@/lib/utils";
import { NONE, useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { ghostName } from "../mobile/life-logic";
import { useScreen } from "../screen";

const close = () => useScreen.getState().abrir(null);

/**
 * **My arrows** (right click on the empty battlefield): each attack or target
 * arrow I have placed, to remove only the unwanted one (`quitarFlecha`) instead
 * of all of them. The one pointed at is highlighted on the table
 * (`flechaResaltada`, read by `arrows.tsx`).
 */
export function MyArrowsDialog() {
	const { t } = useLang();
	const me = useTable((s) => s.yo);
	const all = useTable((s) => s.general?.flechas ?? NONE);
	const cards = useTable((s) => s.cartas);
	const players = useTable((s) => s.jugadores);
	const others = useTable((s) => s.general?.fantasmasExtra ?? NONE).length;
	const highlighted = useScreen((s) => s.flechaResaltada);
	const highlight = useScreen((s) => s.setFlechaResaltada);
	// The place of each one in `general.flechas`, which is what the table paints.
	const ownNotes = useMemo(
		() => all.flatMap((f, i) => (me !== null && f.deJugador === me ? [{ f, i }] : [])),
		[all, me],
	);
	// On close, none highlighted.
	useEffect(() => () => highlight(null), [highlight]);

	const name = (e: Endpoint): string => {
		switch (e.tipo) {
			case "carta":
				return cards[e.id]?.origen?.nombre ?? t("a card");
			case "jugador":
				return e.id === me ? t("You") : (players[e.id]?.nombre ?? "?");
			case "fantasma":
				return ghostName(t, null, others);
			case "otroFantasma":
				return ghostName(t, e.id, others);
		}
	};
	const remove = (f: Arrow) => {
		// The places change when one is removed: the highlighted one would no longer be that one.
		highlight(null);
		void perform({ que: "quitarFlecha", de: f.de, a: f.a, tipo: f.tipo });
	};

	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("My arrows")}</DialogTitle>
					<DialogDescription>
						{t(
							"Remove just the one you don't want. The one you point at is highlighted on the table.",
						)}
					</DialogDescription>
				</DialogHeader>
				<DialogCuerpo>
					{ownNotes.length === 0 ? (
						<p className="p-2.5 text-center text-xs text-muted-foreground">
							{t("You have no arrows on the table.")}
						</p>
					) : (
						<ul className="flex flex-col gap-1 p-1">
							{ownNotes.map(({ f, i }) => {
								const isAttack = f.tipo === "ataque";
								return (
									<li
										key={i}
										className={cn(
											"flex min-w-0 items-center gap-1 rounded-md border pr-1 text-xs transition-colors",
											highlighted === i && "border-primary bg-primary/10",
										)}
									>
										<button
											type="button"
											// touch: tapping the row highlights it (onClick); the trash button next to it removes it.
											onPointerEnter={(e) => e.pointerType === "mouse" && highlight(i)}
											onPointerLeave={(e) => e.pointerType === "mouse" && highlight(null)}
											onFocus={() => highlight(i)}
											onClick={() => highlight(i)}
											className="flex min-w-0 flex-1 items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring"
										>
											<Icon
												icon={isAttack ? "game-icons:crossed-swords" : "game-icons:on-target"}
												className="size-4 shrink-0"
											/>
											<span className="flex min-w-0 flex-1 flex-col">
												<span className="truncate font-medium">
													{name(f.de)} → {name(f.a)}
												</span>
												<span className="text-[10px] text-muted-foreground">
													{isAttack ? t("Attack") : t("Target")}
												</span>
											</span>
										</button>
										<WithTooltip content={t("Remove this arrow")}>
											<Button
												size="icon"
												variant="ghost"
												className="size-7 shrink-0"
												aria-label={t("Remove this arrow")}
												onClick={() => remove(f)}
											>
												<Icon icon="lucide:trash-2" className="size-3.5" />
											</Button>
										</WithTooltip>
									</li>
								);
							})}
						</ul>
					)}
				</DialogCuerpo>
				<DialogFooter>
					<Button
						size="sm"
						variant="outline"
						disabled={ownNotes.length === 0}
						onClick={() => {
							void perform({ que: "quitarFlechas", de: null });
							close();
						}}
					>
						<Icon icon="lucide:unlink" />
						{t("Remove all")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
