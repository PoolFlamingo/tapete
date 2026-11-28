import { useEffect, useRef } from "react";
import type { Format } from "@/bindings/Format";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Input } from "@/components/ui/input";
import { useLibrary } from "@/features/library/store";
import { MAX_NAME_LENGTH, useName } from "../name";
import type { Preparation } from "./net-dialog";

/** The game list selector's value for the whole deck (Radix does not accept ""). */
const WHOLE_DECK = "*";
/** How long to wait for typing to stop before telling the others the name, in ms. */
const NAME_WAIT_MS = 300;

const NO_DECKS: never[] = [];

/** What is applied when the deck or list is changed from the room. */
export type AppliedChoice = { deckId: string; lista: string | null; formato: Format };

/**
 * **What each one chooses in the waiting room**: what they are called and, if
 * playing, with which deck and which game list, as in a local game. The change
 * reaches the others right away: the name when typing stops and the deck as soon
 * as it has been prepared (`aplicar`). What the entry already brought (name,
 * deck and list) stays as it is until something is touched here.
 *
 * The chosen deck and list live in the "Play" entry (`preparar`): the selector
 * here is the same as the one there, not a copy.
 */
export function RoomChoice({
	preparar: prepare,
	juega: plays,
	alNombre: onName,
	aplicar: apply,
}: {
	preparar: Preparation;
	/** Only watching: does not choose a deck. */
	juega: boolean;
	/** Changes the name this app is seen with in the room (`null`: not possible here). */
	alNombre: ((name: string) => void) | null;
	aplicar: (e: AppliedChoice) => void;
}) {
	const { t } = useLang();
	const name = useName((s) => s.nombre);
	const put = useName((s) => s.poner);
	const decks = useLibrary((s) => s.decks) ?? NO_DECKS;

	// The name: it reaches the others when typing stops.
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

	// The deck and list: applied when the person touches them here, with the deck's
	// lists already read (otherwise, two changes in a row would go out).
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
				<Row etiqueta={t("Your name")}>
					<div className="relative">
						<Icon
							icon="lucide:user"
							className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={name}
							onChange={(e) => put(e.target.value)}
							placeholder={t("Player")}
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
						<Row etiqueta={t("Game list")}>
							{prepare.pideLista && l.listas.length === 0 ? (
								<span className="text-xs text-muted-foreground">{t("None yet")}</span>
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
														etiqueta: t("Whole deck ({n})", { n: l.cuentan }),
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
								"This deck has {n} cards and Commander is played with 100: make a list with the commander and 99 more.",
								{ n: l.cuentan },
							)}
						</p>
					)}
				</>
			)}
		</div>
	);
}
