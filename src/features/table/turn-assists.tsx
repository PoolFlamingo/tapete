import { useEffect, useRef, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import * as op from "./operations";

/** Lo que duran los botones del principio del turno, en ms. */
const VISIBLE_MS = 10_000;

type TurnButton = "enderezar" | "robar" | "rad";

/**
 * **Las ayudas de la mesa en pantalla** (no son reglas):
 *
 * - al empezar mi turno, si las ayudas de enderezar o robar están apagadas,
 *   salen sus botones (en ese orden) durante 10 s; con contadores de rad,
 *   también el recordatorio de moler;
 * - el monarca tiene siempre a mano su «Robar».
 *
 * Los avisos de vida a 0, veneno y comandante los da `muerte.tsx`, con lo
 * que dice Rust (`fueraDeJuego`).
 */
export function TurnAssists() {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const turnNumber = useTable((s) => s.general?.turno.numero ?? 0);
	const active = useTable((s) => s.general?.turno.activo === me);
	const assists = useTable((s) => s.opciones?.ayudas);
	const rad = useTable((s) => s.jugadores[me]?.contadores.rad ?? 0);
	const monarch = useTable((s) => s.general?.designaciones.monarca === me);
	const end = useTable((s) => s.general?.fin != null);
	const [buttons, setButtons] = useState<TurnButton[]>([]);
	const seenTurn = useRef(0);

	useEffect(() => {
		if (!active || turnNumber === 0 || seenTurn.current === turnNumber || !assists) return;
		seenTurn.current = turnNumber;
		const list: TurnButton[] = [];
		if (!assists.enderezarAlEmpezar) list.push("enderezar");
		if (!assists.robarAlEmpezar) list.push("robar");
		if (rad > 0) list.push("rad");
		setButtons(list);
	}, [active, turnNumber, assists, rad]);

	useEffect(() => {
		if (buttons.length === 0) return;
		const id = window.setTimeout(() => setButtons([]), VISIBLE_MS);
		return () => window.clearTimeout(id);
	}, [buttons]);

	const remove = (b: TurnButton) => setButtons((l) => l.filter((x) => x !== b));
	if (end || (buttons.length === 0 && !monarch)) return null;
	return (
		<div className="flex flex-col items-end gap-1.5">
			{buttons.map((b) => (
				<Button
					key={b}
					size="sm"
					variant="secondary"
					className="animate-in rounded-full shadow-lg fade-in slide-in-from-right-4"
					onClick={() => {
						remove(b);
						if (b === "enderezar") void op.untapAll();
						else if (b === "robar") void op.drawCards();
						else void op.mill(rad);
					}}
				>
					{b === "enderezar" ? (
						<>
							<Icon icon="lucide:rotate-ccw" className="size-3.5" />
							{t("Enderezar todo")}
						</>
					) : b === "robar" ? (
						<>
							<Icon icon="lucide:hand" className="size-3.5" />
							{t("Robar")}
						</>
					) : (
						<>
							<Icon icon="game-icons:tombstone" className="size-3.5" />
							{t("Rad: moler {n}", { n: rad })}
						</>
					)}
				</Button>
			))}
			{monarch && (
				<Button
					size="sm"
					variant="secondary"
					className="rounded-full shadow-lg"
					onClick={() => void perform({ que: "robar", n: 1 })}
				>
					<Icon icon="game-icons:crown" className="size-3.5 text-amber-400" />
					{t("Robar (monarca)")}
				</Button>
			)}
		</div>
	);
}
