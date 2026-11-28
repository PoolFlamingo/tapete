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
			<FilterBlock titulo={t("Roles")}>
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Worked out from each card's rules text, so take it as a guide. A card can have several roles. The button on the right selects those cards in the deck.",
					)}
				</p>
				<FriendList
					ancho="9rem"
					filas={used.map((r) => ({
						k: r.key,
						n: r.count,
						txt: t(ROLES[r.key]?.nombre ?? r.key),
					}))}
					vacio={t("None detected.")}
				/>
			</FilterBlock>
			<FilterBlock titulo={t("Cards for each role")}>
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
						{t("No cards: {f}", {
							f: without.map((r) => t(ROLES[r.key]?.nombre ?? r.key)).join(", "),
						})}
					</p>
				)}
			</FilterBlock>
		</div>
	);
}
