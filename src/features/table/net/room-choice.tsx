import { useEffect, useRef } from "react";
import type { Format } from "@/bindings/Format";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Input } from "@/components/ui/input";
import { useLibrary } from "@/features/library/store";
import { MAX_NAME_LENGTH, useName } from "../name";
import type { Preparation } from "./net-dialog";

/** El valor del selector de listas para jugar con el deck entero (Radix no admite «»). */
const WHOLE_DECK = "*";
/** Lo que se espera a que se pare de escribir para contar el nombre a los demás, en ms. */
const NAME_WAIT_MS = 300;

const NO_DECKS: never[] = [];

/** Lo que se aplica cuando se cambia el deck o la lista desde la sala. */
export type AppliedChoice = { deckId: string; lista: string | null; formato: Format };

/**
 * **Lo que cada uno elige en la sala de espera**: cómo se llama y, si juega,
 * con qué deck y qué lista para jugar, igual que en una partida local. El
 * cambio llega a los demás al momento: el nombre al dejar de escribir y el
 * deck en cuanto se ha preparado (`aplicar`). Lo que ya traía la entrada
 * (nombre, deck y lista) se queda como está hasta que se toque algo aquí.
 *
 * El deck y la lista elegidos viven en la entrada de «Jugar» (`preparar`): el
 * selector de aquí es el mismo que el de allí, no una copia.
 */
export function RoomChoice({
	preparar: prepare,
	juega: plays,
	alNombre: onName,
	aplicar: apply,
}: {
	preparar: Preparation;
	/** Solo mira: no elige deck. */
	juega: boolean;
	/** Cambia el nombre con el que se ve a esta app en la sala (`null`: no se puede aquí). */
	alNombre: ((name: string) => void) | null;
	aplicar: (e: AppliedChoice) => void;
}) {
	const { t } = useLang();
	const name = useName((s) => s.nombre);
	const put = useName((s) => s.poner);
	const decks = useLibrary((s) => s.decks) ?? NO_DECKS;

	// El nombre: a los demás les llega al dejar de escribir.
	const reported = useRef(name.trim());
	useEffect(() => {
		const clean = name.trim();
		if (!onName || !clean || clean === reported.current) return;
		const id = window.setTimeout(() => {
			reported.current = clean;
			onName(clean);
		}, NAME_WAIT_MS);
		return () => window.clearTimeout(id);
	}, [name, onName]);

	// El deck y la lista: se aplican cuando la persona los toca aquí, con las
	// listas del deck ya leídas (si no, saldrían dos cambios seguidos).
	const touched = useRef(false);
	const applied = useRef("");
	const { deckId, lista: list, sinLista: noList, listo: ready, formato: format } = prepare;
	useEffect(() => {
		if (!touched.current || !plays || !deckId || !ready || noList) return;
		const key = `${deckId}|${list ?? ""}`;
		if (key === applied.current) return;
		applied.current = key;
		touched.current = false;
		apply({ deckId, lista: list, formato: format });
	}, [deckId, list, noList, ready, format, plays, apply]);

	const l = prepare.listas;
	return (
		<div className="flex flex-col gap-1.5 rounded-lg border bg-card/40 p-2.5">
			{onName && (
				<Row etiqueta={t("Tu nombre")}>
					<div className="relative">
						<Icon
							icon="lucide:user"
							className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={name}
							onChange={(e) => put(e.target.value)}
							placeholder={t("Jugador")}
							maxLength={MAX_NAME_LENGTH}
							className="h-7 w-44 pl-7 text-xs"
						/>
					</div>
				</Row>
			)}
			{plays && (
				<>
					<Row etiqueta={t("Deck")}>
						<SelectField<string>
							valor={prepare.deckId ?? ""}
							onChange={(v) => {
								touched.current = true;
								prepare.elegirDeck(v);
							}}
							opciones={decks.map((d) => ({ valor: d.id, etiqueta: d.name }))}
							ancho="w-44"
						/>
					</Row>
					{prepare.deckId && l && (
						<Row etiqueta={t("Lista para jugar")}>
							{prepare.pideLista && l.listas.length === 0 ? (
								<span className="text-xs text-muted-foreground">{t("Ninguna todavía")}</span>
							) : (
								<SelectField<string>
									valor={prepare.lista ?? WHOLE_DECK}
									onChange={(v) => {
										touched.current = true;
										prepare.elegirLista(v === WHOLE_DECK ? null : v);
									}}
									opciones={[
										...(prepare.pideLista
											? []
											: [
													{
														valor: WHOLE_DECK,
														etiqueta: t("Todo el deck ({n})", { n: l.cuentan }),
													},
												]),
										...l.listas.map((x) => ({ valor: x.id, etiqueta: x.nombre })),
									]}
									ancho="w-44"
								/>
							)}
						</Row>
					)}
					{prepare.sinLista && l && (
						<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
							<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
							{t(
								"Este deck tiene {n} cartas y en Commander se juega con 100: haz una lista con el comandante y 99 más.",
								{ n: l.cuentan },
							)}
						</p>
					)}
				</>
			)}
		</div>
	);
}
