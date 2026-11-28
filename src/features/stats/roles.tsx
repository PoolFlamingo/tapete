import type { DeckStats } from "@/bindings/DeckStats";
import { useLang } from "@/components/language-provider";
import { CardList, FilterBlock, FriendList } from "./parts";
import { ROLES } from "./texts";

/** What each card does: ramp, draw, removal… */
export function RolesTab({ s }: { s: DeckStats }) {
	const { t } = useLang();
	const used = s.roles.filter((r) => r.count > 0);
	const without = s.roles.filter((r) => r.count === 0);
	return (
		<div className="flex flex-col gap-2.5">
			<FilterBlock title={t("Roles")}>
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Worked out from each card's rules text, so take it as a guide. A card can have several roles. The button on the right selects those cards in the deck.",
					)}
				</p>
				<FriendList
					width="9rem"
					rows={used.map((r) => ({
						k: r.key,
						n: r.count,
						txt: t(ROLES[r.key]?.name ?? r.key),
					}))}
					empty={t("None detected.")}
				/>
			</FilterBlock>
			<FilterBlock title={t("Cards for each role")}>
				<div className="flex flex-col gap-1">
					{used.map((r) => (
						<CardList
							key={r.key}
							title={t(ROLES[r.key]?.name ?? r.key)}
							help={t(ROLES[r.key]?.help ?? "")}
							cards={r.cards}
						/>
					))}
				</div>
				{without.length > 0 && (
					<p className="text-[11px] text-muted-foreground">
						{t("No cards: {filter}", {
							filter: without.map((r) => t(ROLES[r.key]?.name ?? r.key)).join(", "),
						})}
					</p>
				)}
			</FilterBlock>
		</div>
	);
}
