import type { DeckStats } from "@/bindings/DeckStats";
import { useLang } from "@/components/language-provider";
import { CardList, FilterBlock, FriendList } from "./parts";
import { ROLES } from "./texts";

/** Qué hace cada carta: rampa, robo, eliminación… */
export function RolesTab({ s }: { s: DeckStats }) {
	const { t } = useLang();
	const used = s.roles.filter((r) => r.count > 0);
	const without = s.roles.filter((r) => r.count === 0);
	return (
		<div className="flex flex-col gap-2.5">
			<FilterBlock titulo={t("Funciones")}>
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Se deduce del texto de reglas de cada carta: es orientativo. Una carta puede tener varias funciones. El botón de la derecha selecciona esas cartas en el deck.",
					)}
				</p>
				<FriendList
					ancho="9rem"
					filas={used.map((r) => ({
						k: r.key,
						n: r.count,
						txt: t(ROLES[r.key]?.nombre ?? r.key),
					}))}
					vacio={t("No se ha detectado ninguna.")}
				/>
			</FilterBlock>
			<FilterBlock titulo={t("Cartas de cada función")}>
				<div className="flex flex-col gap-1">
					{used.map((r) => (
						<CardList
							key={r.key}
							titulo={t(ROLES[r.key]?.nombre ?? r.key)}
							ayuda={t(ROLES[r.key]?.ayuda ?? "")}
							cartas={r.cards}
						/>
					))}
				</div>
				{without.length > 0 && (
					<p className="text-[11px] text-muted-foreground">
						{t("Sin cartas: {f}", {
							f: without.map((r) => t(ROLES[r.key]?.nombre ?? r.key)).join(", "),
						})}
					</p>
				)}
			</FilterBlock>
		</div>
	);
}
