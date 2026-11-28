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

/** Una tirada de muestra: un d20 en 20, un d6 en 6 y una moneda de cara. */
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
 * **Ajustes > Mesa > Dados y monedas**: el aspecto de tus dados y tu moneda
 * (`mesa/dados.rs`) con una muestra que se tira con «Probar» como en la mesa
 * (`TiradaEnVivo`: 3D con física y sombras, o el nivel de Ajustes), y el
 * sonido. Los colores se guardan al soltar (un momento después de cambiar).
 */
export function DiceSettings() {
	const { t, mensaje: message } = useLang();
	const view = useDiceAppearance((s) => s.vista);
	const [local, setLocal] = useState<DiceLook>(view?.aspecto ?? FACTORY_APPEARANCE);
	const [seed, setSeed] = useState(1);
	const [playSound, setPlaySound] = useState(false);
	const [busy, setBusy] = useState(false);
	const wait = useRef<number | undefined>(undefined);
	// «Del color del jugador» es el color de la app: el mismo que llevan tus dados en la mesa.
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
				filters: [{ name: t("Imágenes"), extensions: ["png", "jpg", "jpeg", "webp"] }],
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
				{t("Dados y monedas")}
			</h4>
			<div className="relative h-52 overflow-hidden rounded-xl border bg-muted/30">
				{/* Como en la mesa: 3D con física y sombras (o el nivel de Ajustes). */}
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
					{t("Probar")}
				</Button>
			</div>
			<SwitchRow
				etiqueta={t("Del color del jugador")}
				ayuda={t(
					"En solitario y en red, tus dados llevan el color de la app; en una partida local de varios, cada jugador tira con el color de su asiento.",
				)}
				valor={local.color === null}
				onChange={(v) => change({ color: v ? null : appColor })}
			/>
			{local.color !== null && (
				<Row etiqueta={t("Color del dado")}>
					<input
						type="color"
						value={local.color}
						onChange={(e) => change({ color: e.target.value })}
						aria-label={t("Color del dado")}
						className="h-7 w-12 cursor-pointer rounded-md border bg-transparent p-0.5"
					/>
				</Row>
			)}
			<Row etiqueta={t("Color de los números")}>
				<input
					type="color"
					value={local.numeros}
					onChange={(e) => change({ numeros: e.target.value })}
					aria-label={t("Color de los números")}
					className="h-7 w-12 cursor-pointer rounded-md border bg-transparent p-0.5"
				/>
			</Row>
			<Row etiqueta={t("Acabado")}>
				<SelectField<DiceLook["acabado"]>
					valor={local.acabado}
					onChange={(v) => change({ acabado: v })}
					opciones={[
						{ valor: "liso", etiqueta: t("Liso") },
						{ valor: "nacarado", etiqueta: t("Nacarado") },
						{ valor: "marmol", etiqueta: t("Mármol") },
						{ valor: "purpurina", etiqueta: t("Purpurina") },
						{ valor: "translucido", etiqueta: t("Translúcido") },
					]}
				/>
			</Row>
			<Row
				etiqueta={t("Imagen propia")}
				ayuda={t("Va en cada cara, debajo de los números, en lugar del color y el acabado.")}
			>
				<div className="flex items-center gap-1.5">
					{view?.imagen && local.imagen && (
						<img src={view.imagen} alt="" className="size-7 rounded-md border object-cover" />
					)}
					<Button size="sm" variant="outline" disabled={busy} onClick={() => void image(false)}>
						<Icon icon="lucide:image-plus" className="size-3.5" />
						{t("Elegir…")}
					</Button>
					{local.imagen && (
						<Button
							size="sm"
							variant="ghost"
							disabled={busy}
							onClick={() => void image(true)}
							aria-label={t("Quitar la imagen")}
						>
							<Icon icon="lucide:x" className="size-3.5" />
						</Button>
					)}
				</div>
			</Row>
			<Row etiqueta={t("Moneda")}>
				<SelectField<DiceLook["moneda"]>
					valor={local.moneda}
					onChange={(v) => change({ moneda: v })}
					opciones={[
						{ valor: "oro", etiqueta: t("Oro") },
						{ valor: "plata", etiqueta: t("Plata") },
						{ valor: "cobre", etiqueta: t("Cobre") },
					]}
				/>
			</Row>
		</>
	);
}
