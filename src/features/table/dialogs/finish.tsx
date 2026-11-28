import { useState } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import type { WinMethod } from "@/bindings/WinMethod";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { standingWinners } from "../game-end-logic";
import { useScreen } from "../screen";

export const WIN_METHODS: { valor: WinMethod; nombre: string }[] = [
	{ valor: "combate", nombre: markForTranslation("Combate") },
	{ valor: "combo", nombre: markForTranslation("Combo") },
	{ valor: "comandante", nombre: markForTranslation("Daño de comandante") },
	{ valor: "veneno", nombre: markForTranslation("Veneno") },
	{ valor: "moler", nombre: markForTranslation("Moler") },
	{ valor: "alternativa", nombre: markForTranslation("Victoria alternativa") },
	{ valor: "noCombate", nombre: markForTranslation("Daño sin combate") },
	{ valor: "concesion", nombre: markForTranslation("Concesión") },
	{ valor: "empate", nombre: markForTranslation("Empate") },
];

/**
 * **Terminar la partida** (`capturas/pablo/21.jpg`, sin valoraciones): quién
 * sigue en pie y quién quedó fuera, quién ganó (o varios: empate o un
 * equipo) y cómo. Terminar es definitivo; después, «Otra partida» o salir.
 */
export function FinishDialog() {
	const { t } = useLang();
	const seats = useTable((s) => s.asientos);
	const players = useTable((s) => s.jugadores);
	const isSolo = seats.length === 1;
	// Si solo queda uno en pie (o un equipo), se propone como ganador.
	const [winners, setWinners] = useState<PlayerId[]>(() =>
		isSolo
			? [seats[0] ?? 0]
			: standingWinners(seats, (id) => {
					const j = useTable.getState().jugadores[id];
					return j ? { eliminado: j.eliminado != null, equipo: j.equipo } : undefined;
				}),
	);
	const [how, setHow] = useState<WinMethod>("combate");
	const [note, setNote] = useState("");
	// Un teléfono de lado (~390 dp de alto): «cómo» y la nota en una fila y los botones
	// también, para que «Terminar» se vea sin desplazar.
	const { tamano: sizePercent, horizontal } = useFormFactor();
	const sideways = sizePercent === "movil" && horizontal;
	const close = () => useScreen.getState().abrir(null);
	const toggle = (j: PlayerId) =>
		setWinners((g) => (g.includes(j) ? g.filter((x) => x !== j) : [...g, j]));
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("¿Quién ganó?")}</DialogTitle>
					<DialogDescription>
						{t("Terminar es definitivo: la partida ya no se puede seguir.")}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-1.5">
					{seats.map((id) => {
						const j = players[id];
						if (!j) return null;
						return (
							<button
								key={id}
								type="button"
								onClick={() => toggle(id)}
								className={cn(
									"flex items-center justify-between rounded-lg border px-2.5 py-1.5 text-xs",
									winners.includes(id) && "border-primary bg-primary/10",
								)}
							>
								<span className="flex items-center gap-1.5">
									<span className="size-2.5 rounded-full" style={{ background: j.color }} />
									{j.nombre}
								</span>
								<span className="text-muted-foreground">
									{!j.eliminado
										? t("Sigue en pie")
										: j.eliminado.por === null || players[j.eliminado.por] === undefined
											? t("Fuera en la ronda {r}", { r: j.eliminado.ronda })
											: t("Fuera en la ronda {r}, por {quien}", {
													r: j.eliminado.ronda,
													quien: players[j.eliminado.por]?.nombre ?? "?",
												})}
								</span>
							</button>
						);
					})}
					{isSolo && (
						<button
							type="button"
							onClick={() => setWinners([])}
							className={cn(
								"rounded-lg border px-2.5 py-1.5 text-left text-xs",
								winners.length === 0 && "border-primary bg-primary/10",
							)}
						>
							{t("El rival (perdí)")}
						</button>
					)}
				</div>
				<div className={cn("flex gap-2.5", sideways ? "flex-row" : "flex-col")}>
					<SelectField<WinMethod>
						valor={how}
						onChange={setHow}
						opciones={WIN_METHODS.map((c) => ({ valor: c.valor, etiqueta: t(c.nombre) }))}
						ancho={sideways ? "w-1/2" : "w-full"}
					/>
					<Input
						value={note}
						onChange={(e) => setNote(e.target.value)}
						maxLength={200}
						placeholder={t("Una nota (opcional)")}
						className={cn("h-8 text-xs", sideways && "w-1/2")}
					/>
				</div>
				{/* Con `!`: `DialogoAdaptable` apila el pie en el móvil con una regla que pesa más. */}
				<DialogFooter className={cn(sideways && "!flex-row [&>*]:flex-1")}>
					<Button variant="outline" onClick={close}>
						{t("Cancelar")}
					</Button>
					<Button
						onClick={() => {
							close();
							void perform({
								que: "terminar",
								resultado: { ganadores: winners, como: how, nota: note },
							});
						}}
					>
						<Icon icon="game-icons:checkered-flag" className="size-4" />
						{t("Terminar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
