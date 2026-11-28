import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuRow } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { pendingItems, useFriends } from "@/stores/friends-store";

function CountBadge({ n }: { n: number }) {
	if (n === 0) return null;
	return (
		<span className="absolute -top-1 -right-1 min-w-4 rounded-full bg-primary px-1 text-center text-[10px] leading-4 font-semibold text-primary-foreground tabular-nums">
			{n > 99 ? "99+" : n}
		</span>
	);
}

/** La entrada a «Amigos» en la barra de arriba (escritorio), con lo que hay por mirar. */
export function FriendsButton() {
	const { t } = useLang();
	const n = useFriends((s) => pendingItems(s.estado));
	const label = n > 0 ? `${t("Friends")}: ${n}` : t("Friends");
	return (
		<WithTooltip content={label}>
			<Button
				size="icon-sm"
				variant="ghost"
				className="relative"
				aria-label={label}
				data-tutorial="amigos"
				onClick={() => useFriends.getState().abrir()}
			>
				<Icon icon="lucide:users" className="size-4" />
				<CountBadge n={n} />
			</Button>
		</WithTooltip>
	);
}

/** La entrada a «Amigos» en la hoja «Más» del móvil. */
export function FriendsRow() {
	const { t } = useLang();
	const n = useFriends((s) => pendingItems(s.estado));
	return (
		<MenuRow
			icono="lucide:users"
			texto={t("Friends")}
			onClick={() => useFriends.getState().abrir()}
			extra={
				n > 0 ? (
					<span className="rounded-full bg-primary px-1.5 text-[10px] font-semibold text-primary-foreground tabular-nums">
						{n}
					</span>
				) : undefined
			}
		/>
	);
}

/** El punto del «Más» del móvil cuando hay algo de amigos por mirar. */
export function FriendsDot() {
	const n = useFriends((s) => pendingItems(s.estado));
	if (n === 0) return null;
	return <span className="absolute -top-0.5 -left-1 size-2 rounded-full bg-primary" />;
}
