import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { DiceLook } from "@/bindings/DiceLook";
import { Row, SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	FACTORY_APPEARANCE,
	styleFor,
	useAppColor,
	useDiceAppearance,
} from "@/features/table/dice/appearance";
import { LiveRoll } from "@/features/table/dice/en-vivo";
import type { DiceRoll } from "@/features/table/dice/queue";
import { openForImport } from "@/lib/dialogs";

/** A sample roll: a d20 on 20, a d6 on 6 and a coin on heads. */
function sampleRoll(seed: number): DiceRoll {
	return {
		id: seed,
		actor: null,
		semilla: seed,
		piezas: [
			{ forma: "dado", tipo: 20, valor: 20 },
			{ forma: "dado", tipo: 6, valor: 6 },
			{ forma: "moneda", cara: true },
		],
		cambio: { tipo: "monedas", lanzamientos: [[true]], hastaPerder: false, semillaAnimacion: 0 },
	};
}

/**
 * **Settings > Table > Dice and coins**: the look of your dice and your coin (`table/dice.rs`) with
 * a sample that is rolled with “Try” as at the table (`LiveRoll`: 3D with physics and shadows, or
 * the level from Settings), and the sound. The colors are saved on release (a moment after
 * changing).
 */
export function DiceSettings() {
	const { t, mensaje: message } = useLang();
	const view = useDiceAppearance((s) => s.vista);
	const [local, setLocal] = useState<DiceLook>(view?.aspecto ?? FACTORY_APPEARANCE);
	const [seed, setSeed] = useState(1);
	const [playSound, setPlaySound] = useState(false);
	const [busy, setBusy] = useState(false);
	const wait = useRef<number | undefined>(undefined);
	// “The player's color” is the app color: the same one your dice have at the table.
	const appColor = useAppColor();

	useEffect(() => {
		void useDiceAppearance.getState().cargar();
	}, []);
	useEffect(() => {
		if (view) setLocal(view.aspecto);
	}, [view]);
	useEffect(() => () => window.clearTimeout(wait.current), []);

	const change = (c: Partial<DiceLook>) => {
		const next = { ...local, ...c };
		setLocal(next);
		window.clearTimeout(wait.current);
		wait.current = window.setTimeout(() => {
			useDiceAppearance
				.getState()
				.poner(next)
				.catch((e) => toast.error(message(e)));
		}, 250);
	};

	const image = async (remove: boolean) => {
		let path: string | null = null;
		if (!remove) {
			const paths = await openForImport({
				multiple: false,
				filters: [{ name: t("Images"), extensions: ["png", "jpg", "jpeg", "webp"] }],
			});
			if (!paths?.[0]) return;
			path = paths[0];
		}
		setBusy(true);
		try {
			await useDiceAppearance.getState().ponerImagen(path);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(false);
		}
	};

	const style = useMemo(
		() =>
			styleFor(
				{ aspecto: local, imagen: local.imagen ? (view?.imagen ?? null) : null },
				appColor,
				true,
			),
		[local, view, appColor],
	);
	const roll = useMemo(() => sampleRoll(seed), [seed]);

	return (
		<>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
				{t("Dice and coins")}
			</h4>
			<div className="relative h-52 overflow-hidden rounded-xl border bg-muted/30">
				{/* As at the table: 3D with physics and shadows (or the level from Settings). */}
				<LiveRoll tirada={roll} estilo={style} sonido={playSound} className="absolute inset-0" />
				<Button
					size="sm"
					variant="outline"
					className="absolute right-2.5 bottom-2.5"
					onClick={() => {
						setPlaySound(true);
						setSeed((s) => s + 1);
					}}
				>
					<Icon icon="lucide:dices" className="size-3.5" />
					{t("Try it")}
				</Button>
			</div>
			<SwitchRow
				etiqueta={t("Player's colour")}
				ayuda={t(
					"In solo and online games, your dice use the app's colour; in a local game with several players, each player rolls with their seat colour.",
				)}
				valor={local.color === null}
				onChange={(v) => change({ color: v ? null : appColor })}
			/>
			{local.color !== null && (
				<Row etiqueta={t("Die colour")}>
					<input
						type="color"
						value={local.color}
						onChange={(e) => change({ color: e.target.value })}
						aria-label={t("Die colour")}
						className="h-7 w-12 cursor-pointer rounded-md border bg-transparent p-0.5"
					/>
				</Row>
			)}
			<Row etiqueta={t("Number colour")}>
				<input
					type="color"
					value={local.numeros}
					onChange={(e) => change({ numeros: e.target.value })}
					aria-label={t("Number colour")}
					className="h-7 w-12 cursor-pointer rounded-md border bg-transparent p-0.5"
				/>
			</Row>
			<Row etiqueta={t("Finish")}>
				<SelectField<DiceLook["acabado"]>
					valor={local.acabado}
					onChange={(v) => change({ acabado: v })}
					opciones={[
						{ valor: "liso", etiqueta: t("Plain") },
						{ valor: "nacarado", etiqueta: t("Pearl") },
						{ valor: "marmol", etiqueta: t("Marble") },
						{ valor: "purpurina", etiqueta: t("Glitter") },
						{ valor: "translucido", etiqueta: t("Translucent") },
					]}
				/>
			</Row>
			<Row
				etiqueta={t("Custom image")}
				ayuda={t("Shown on every face, under the numbers, instead of the colour and finish.")}
			>
				<div className="flex items-center gap-1.5">
					{view?.imagen && local.imagen && (
						<img src={view.imagen} alt="" className="size-7 rounded-md border object-cover" />
					)}
					<Button size="sm" variant="outline" disabled={busy} onClick={() => void image(false)}>
						<Icon icon="lucide:image-plus" className="size-3.5" />
						{t("Choose…")}
					</Button>
					{local.imagen && (
						<Button
							size="sm"
							variant="ghost"
							disabled={busy}
							onClick={() => void image(true)}
							aria-label={t("Remove the image")}
						>
							<Icon icon="lucide:x" className="size-3.5" />
						</Button>
					)}
				</div>
			</Row>
			<Row etiqueta={t("Coin")}>
				<SelectField<DiceLook["moneda"]>
					valor={local.moneda}
					onChange={(v) => change({ moneda: v })}
					opciones={[
						{ valor: "oro", etiqueta: t("Gold") },
						{ valor: "plata", etiqueta: t("Silver") },
						{ valor: "cobre", etiqueta: t("Copper") },
					]}
				/>
			</Row>
		</>
	);
}
