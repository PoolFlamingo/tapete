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
	suave: markForTranslation("Suave"),
	media: markForTranslation("Media"),
	intensa: markForTranslation("Intensa"),
	extrema: markForTranslation("Extrema"),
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
			titulo={t("Mesa de juego")}
			icono={<Icon icon="lucide:swords" className="size-3.5" />}
			abiertaAlPrincipio={false}
			fija={fixed}
		>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Jugar")}</h4>
			<SwitchRow
				etiqueta={t("Ofrecer el bono de auras y equipos al adjuntarlos")}
				valor={m.ofrecerBono}
				onChange={(v) => set({ ofrecerBono: v })}
			/>
			<SwitchRow
				etiqueta={t("Ver la vida del fantasma en solitario")}
				valor={m.fantasma}
				onChange={(v) => set({ fantasma: v })}
			/>
			<SwitchRow
				etiqueta={t("En red, ver cómo mueven los demás y mostrarles mi cursor")}
				valor={m.movimientoEnVivo}
				onChange={(v) => set({ movimientoEnVivo: v })}
			/>
			{/* Un ajuste por formato: en el móvil, de fábrica encendido; en escritorio, apagado. */}
			<SwitchRow
				etiqueta={mobile ? t("Enfocar al jugador activo") : t("Seguir al jugador del turno")}
				valor={mobile ? m.seguirTurnoLocal : m.seguirTurnoEscritorio}
				onChange={(v) => set(mobile ? { seguirTurnoLocal: v } : { seguirTurnoEscritorio: v })}
			/>
			<SwitchRow
				etiqueta={t("Ruleta al sortear quién empieza")}
				valor={m.ruletaEmpieza}
				onChange={(v) => set({ ruletaEmpieza: v })}
			/>
			<Row etiqueta={t("Sparring al empezar en solitario")}>
				<SelectField<Intensity>
					valor={m.sparring}
					onChange={(v) => set({ sparring: v })}
					opciones={INTENSITIES.map((i) => ({ valor: i.valor, etiqueta: t(i.nombre) }))}
				/>
			</Row>
			<SwitchRow
				etiqueta={t("Mantener pulsado abre el menú de la carta")}
				valor={m.clicSostenido}
				onChange={(v) => set({ clicSostenido: v })}
			/>
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Tablero")}</h4>
			<SliderRow
				etiqueta={t("Tamaño de las cartas del campo")}
				valor={m.tamanoCartas}
				onChange={(v) => set({ tamanoCartas: v })}
				min={25}
				max={200}
				paso={5}
				sufijo=" %"
			/>
			<SliderRow
				etiqueta={t("Tamaño de la vista grande")}
				valor={m.vistaGrande}
				onChange={(v) => set({ vistaGrande: v })}
				min={200}
				max={500}
				paso={10}
				sufijo=" px"
			/>
			<SwitchRow
				etiqueta={t("Panel de estado junto a la vista grande")}
				valor={m.panelEstado}
				onChange={(v) => set({ panelEstado: v })}
			/>
			<SwitchRow
				etiqueta={t("Efecto 3D: la carta arrastrada se levanta y la mano tiene profundidad")}
				valor={m.efecto3d}
				onChange={(v) => set({ efecto3d: v })}
			/>
			{m.efecto3d && (
				<Row etiqueta={t("Profundidad del efecto 3D")}>
					<SelectField<Intensity3d>
						valor={m.intensidad3d}
						onChange={(v) => set({ intensidad3d: v })}
						opciones={INTENSITIES_3D.map((i) => ({ valor: i, etiqueta: t(NAMES_3D[i]) }))}
					/>
				</Row>
			)}
			<DiceSettings />
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">{t("Sonidos")}</h4>
			<SwitchRow
				etiqueta={t("Sonido de los dados y las monedas")}
				valor={m.sonidoDados}
				onChange={(v) => set({ sonidoDados: v })}
			/>
			<SwitchRow
				etiqueta={t("Sonido de las cartas (barajar, robar, girar, jugar)")}
				valor={m.sonidoCartas}
				onChange={(v) => set({ sonidoCartas: v })}
			/>
			<SwitchRow
				etiqueta={t("Sonido al pasar el turno y cuando es el tuyo")}
				valor={m.sonidoTurno}
				onChange={(v) => set({ sonidoTurno: v })}
			/>
			<SwitchRow
				etiqueta={t("Sonido de los mensajes y del fantasma del sparring")}
				valor={m.sonidoChat}
				onChange={(v) => set({ sonidoChat: v })}
			/>
			<SwitchRow
				etiqueta={t("Sonidos y dados en las repeticiones")}
				valor={m.efectosRepeticion}
				onChange={(v) => set({ efectosRepeticion: v })}
			/>
			<SliderRow
				etiqueta={t("Volumen")}
				valor={m.volumen}
				onChange={(v) => set({ volumen: v })}
				min={0}
				max={100}
				paso={5}
				sufijo=" %"
			/>
			{!inGame && <NetIdentity />}
			<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
				{t("Rendimiento")}
			</h4>
			<Row etiqueta={t("Calidad de las imágenes del campo")}>
				<SelectField<string>
					valor={String(m.calidad)}
					onChange={(v) => set({ calidad: Number(v) as 146 | 244 | 488 })}
					opciones={[
						{ valor: "146", etiqueta: t("Baja") },
						{ valor: "244", etiqueta: t("Media") },
						{ valor: "488", etiqueta: t("Alta") },
					]}
				/>
			</Row>
			<Row etiqueta={t("Dados y monedas")}>
				<SelectField<DiceLevel>
					valor={m.dados}
					onChange={(v) => set({ dados: v })}
					opciones={[
						{ valor: "auto", etiqueta: t("Automático") },
						{ valor: "3d", etiqueta: t("3D con física") },
						{ valor: "css", etiqueta: t("3D ligero") },
						{ valor: "2d", etiqueta: t("2D") },
					]}
				/>
			</Row>
			<SwitchRow
				etiqueta={t("Reducir animaciones")}
				valor={m.reducirAnimaciones}
				onChange={(v) => set({ reducirAnimaciones: v })}
			/>
			<SwitchRow etiqueta={t("Sombras")} valor={m.sombras} onChange={(v) => set({ sombras: v })} />
			<SwitchRow
				etiqueta={t("Contador de fotogramas")}
				valor={m.fps}
				onChange={(v) => set({ fps: v })}
			/>
			<button
				type="button"
				onClick={performanceMode}
				className="self-start text-xs text-primary underline-offset-2 hover:underline"
			>
				{t("Modo rendimiento (todo al mínimo)")}
			</button>
		</FieldSection>
	);
}
