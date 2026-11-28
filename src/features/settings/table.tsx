import type { Intensity } from "@/bindings/Intensity";
import { FieldSection, Row, SelectField, SliderRow, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { INTENSITIES_3D, type Intensity3d } from "@/features/table/depth";
import { PERFORMANCE_MODE } from "@/features/table/fps";
import { INTENSITIES } from "@/features/table/sparring/texts";
import { useMobileTable } from "@/features/table/table-format";
import { type DiceLevel, useUi } from "@/stores/ui-store";
import { DiceSettings } from "./dice-look";
import { NetIdentity } from "./net-identity";

/** El nombre de cada nivel del efecto 3D (cadenas fuente para `t()`). */
const NAMES_3D: Record<Intensity3d, string> = {
	suave: markForTranslation("Soft"),
	media: markForTranslation("Medium##average"),
	intensa: markForTranslation("Strong##intensity"),
	extrema: markForTranslation("Extreme"),
};

/**
 * **Ajustes > Mesa** (`capturas/pablo/19.jpg`): jugar, tablero, dados y
 * monedas (aspecto, `aspecto-dados.tsx`), sonidos (cada tipo con su interruptor
 * y un volumen) y rendimiento.
 */
export function TableSettings({
	fija: fixed = false,
	enPartida: inGame = false,
}: {
	fija?: boolean;
	/** Dentro de la partida (`mesa/dialogos/ajustes.tsx`): sin la identidad de
	 *  red, que no se puede cambiar con una partida abierta. */
	enPartida?: boolean;
}) {
	const { t } = useLang();
	const m = useUi((s) => s.mesa);
	const set = useUi((s) => s.setMesa);
	const mobile = useMobileTable();
	const performanceMode = () => set(PERFORMANCE_MODE);
	return (
		<FieldSection
			id="ajustes-mesa"
			titulo={t("Game table")}
			icono={<Icon icon="lucide:swords" className="size-3.5" />}
			abiertaAlPrincipio={false}
			fija={fixed}
		>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Play")}</h4>
			<SwitchRow
				etiqueta={t("Offer the aura and equipment bonus when attaching them")}
				valor={m.ofrecerBono}
				onChange={(v) => set({ ofrecerBono: v })}
			/>
			<SwitchRow
				etiqueta={t("Show the ghost's life in solo games")}
				valor={m.fantasma}
				onChange={(v) => set({ fantasma: v })}
			/>
			<SwitchRow
				etiqueta={t("In online games, see how the others move and show them my cursor")}
				valor={m.movimientoEnVivo}
				onChange={(v) => set({ movimientoEnVivo: v })}
			/>
			{/* Un ajuste por formato: en el móvil, de fábrica encendido; en escritorio, apagado. */}
			<SwitchRow
				etiqueta={mobile ? t("Follow the active player") : t("Follow the player whose turn it is")}
				valor={mobile ? m.seguirTurnoLocal : m.seguirTurnoEscritorio}
				onChange={(v) => set(mobile ? { seguirTurnoLocal: v } : { seguirTurnoEscritorio: v })}
			/>
			<SwitchRow
				etiqueta={t("Wheel when drawing who goes first")}
				valor={m.ruletaEmpieza}
				onChange={(v) => set({ ruletaEmpieza: v })}
			/>
			<Row etiqueta={t("Sparring when starting solo")}>
				<SelectField<Intensity>
					valor={m.sparring}
					onChange={(v) => set({ sparring: v })}
					opciones={INTENSITIES.map((i) => ({ valor: i.valor, etiqueta: t(i.nombre) }))}
				/>
			</Row>
			<SwitchRow
				etiqueta={t("Long press opens the card menu")}
				valor={m.clicSostenido}
				onChange={(v) => set({ clicSostenido: v })}
			/>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Board")}</h4>
			<SliderRow
				etiqueta={t("Size of battlefield cards")}
				valor={m.tamanoCartas}
				onChange={(v) => set({ tamanoCartas: v })}
				min={25}
				max={200}
				paso={5}
				sufijo=" %"
			/>
			<SliderRow
				etiqueta={t("Size of the large view")}
				valor={m.vistaGrande}
				onChange={(v) => set({ vistaGrande: v })}
				min={200}
				max={500}
				paso={10}
				sufijo=" px"
			/>
			<SwitchRow
				etiqueta={t("Status panel next to the large view")}
				valor={m.panelEstado}
				onChange={(v) => set({ panelEstado: v })}
			/>
			<SwitchRow
				etiqueta={t("3D effect: dragged cards lift off and your hand has depth")}
				valor={m.efecto3d}
				onChange={(v) => set({ efecto3d: v })}
			/>
			{m.efecto3d && (
				<Row etiqueta={t("3D effect depth")}>
					<SelectField<Intensity3d>
						valor={m.intensidad3d}
						onChange={(v) => set({ intensidad3d: v })}
						opciones={INTENSITIES_3D.map((i) => ({ valor: i, etiqueta: t(NAMES_3D[i]) }))}
					/>
				</Row>
			)}
			<DiceSettings />
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Sounds")}</h4>
			<SwitchRow
				etiqueta={t("Dice and coin sounds")}
				valor={m.sonidoDados}
				onChange={(v) => set({ sonidoDados: v })}
			/>
			<SwitchRow
				etiqueta={t("Card sounds (shuffle, draw, tap, play)")}
				valor={m.sonidoCartas}
				onChange={(v) => set({ sonidoCartas: v })}
			/>
			<SwitchRow
				etiqueta={t("Sound when the turn passes and when it's yours")}
				valor={m.sonidoTurno}
				onChange={(v) => set({ sonidoTurno: v })}
			/>
			<SwitchRow
				etiqueta={t("Sound for messages and the sparring ghost")}
				valor={m.sonidoChat}
				onChange={(v) => set({ sonidoChat: v })}
			/>
			<SwitchRow
				etiqueta={t("Sounds and dice in replays")}
				valor={m.efectosRepeticion}
				onChange={(v) => set({ efectosRepeticion: v })}
			/>
			<SliderRow
				etiqueta={t("Volume")}
				valor={m.volumen}
				onChange={(v) => set({ volumen: v })}
				min={0}
				max={100}
				paso={5}
				sufijo=" %"
			/>
			{!inGame && <NetIdentity />}
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
				{t("Performance")}
			</h4>
			<Row etiqueta={t("Battlefield image quality")}>
				<SelectField<string>
					valor={String(m.calidad)}
					onChange={(v) => set({ calidad: Number(v) as 146 | 244 | 488 })}
					opciones={[
						{ valor: "146", etiqueta: t("Low") },
						{ valor: "244", etiqueta: t("Medium##average") },
						{ valor: "488", etiqueta: t("High") },
					]}
				/>
			</Row>
			<Row etiqueta={t("Dice and coins")}>
				<SelectField<DiceLevel>
					valor={m.dados}
					onChange={(v) => set({ dados: v })}
					opciones={[
						{ valor: "auto", etiqueta: t("Automatic") },
						{ valor: "3d", etiqueta: t("3D with physics") },
						{ valor: "css", etiqueta: t("Light 3D") },
						{ valor: "2d", etiqueta: t("2D") },
					]}
				/>
			</Row>
			<SwitchRow
				etiqueta={t("Reduce animations")}
				valor={m.reducirAnimaciones}
				onChange={(v) => set({ reducirAnimaciones: v })}
			/>
			<SwitchRow etiqueta={t("Shadows")} valor={m.sombras} onChange={(v) => set({ sombras: v })} />
			<SwitchRow
				etiqueta={t("Frame rate counter")}
				valor={m.fps}
				onChange={(v) => set({ fps: v })}
			/>
			<button
				type="button"
				onClick={performanceMode}
				className="self-start text-xs text-primary underline-offset-2 hover:underline"
			>
				{t("Performance mode (everything at minimum)")}
			</button>
		</FieldSection>
	);
}
