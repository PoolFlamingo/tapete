import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { MenuRow, MenuSheet } from "@/components/menu-sheet";
import { FriendsDot, FriendsRow } from "@/features/friends/friends-button";
import { cn } from "@/lib/utils";
import { useUi, type View } from "@/stores/ui-store";
import { UpdateButton, UpdateDot, useSettingsNotice } from "./auto-update";

/** The screens that have their own tab at the bottom, in this order. */
export const MOBILE_TABS: { vista: View; icono: string; texto: string }[] = [
	{ vista: "deck", icono: "lucide:layers", texto: markForTranslation("Deck") },
	{ vista: "disenar", icono: "lucide:brush", texto: markForTranslation("Design") },
	{ vista: "biblioteca", icono: "lucide:book-open", texto: markForTranslation("Library") },
	{ vista: "buscar", icono: "lucide:search", texto: markForTranslation("Search") },
	{ vista: "mesa", icono: "game-icons:crossed-swords", texto: markForTranslation("Play") },
];

/**
 * **The bottom tab bar (mobile).** Deck, Design, Library, Search, Play and “More”. It respects the
 * bottom safe area with `env(safe-area-inset-bottom)` (`#root` already has it as padding on touch;
 * that is why it is not repeated here) and hides while the keyboard is open (`data-teclado` on
 * `<html>`, `lib/keyboard.ts`): it takes up room just when it is most needed.
 *
 * `lado` (the phone in landscape): a rail on the left instead of a bottom bar. In landscape there
 * are only about 360 dp of height and every stacked row counts.
 */
export function MobileBottomBar({
	vista: view,
	onCambiar: onSelect,
	onMas: onMore,
	masAbierto: moreOpen,
	lado: side = false,
}: {
	vista: View;
	onCambiar: (v: View) => void;
	onMas: () => void;
	masAbierto: boolean;
	lado?: boolean;
}) {
	const { t } = useLang();
	const updateNotice = useSettingsNotice();
	return (
		<nav
			aria-label={t("Screens")}
			data-tutorial="pestanas"
			className={cn(
				"flex shrink-0 bg-background [[data-teclado]_&]:hidden",
				side ? "order-first w-16 flex-col border-r" : "border-t",
			)}
		>
			{MOBILE_TABS.map((p) => {
				const active = view === p.vista && !moreOpen;
				return (
					<button
						key={p.vista}
						type="button"
						aria-current={active ? "page" : undefined}
						onClick={() => onSelect(p.vista)}
						className={cn(
							"flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-[11px] font-medium",
							side ? "min-h-0" : "min-h-14",
							active ? "text-primary" : "text-muted-foreground",
						)}
					>
						<Icon icon={p.icono} className="size-5" />
						<span className="max-w-full truncate">{t(p.texto)}</span>
					</button>
				);
			})}
			<button
				type="button"
				aria-haspopup="dialog"
				aria-expanded={moreOpen}
				onClick={onMore}
				data-tutorial="ajustes"
				className={cn(
					"relative flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-[11px] font-medium",
					side ? "min-h-0" : "min-h-14",
					moreOpen ? "text-primary" : "text-muted-foreground",
				)}
				aria-label={updateNotice ? `${t("More")}: ${updateNotice}` : t("More")}
			>
				<span className="relative">
					<Icon icon="lucide:menu" className="size-5" />
					<UpdateDot />
					<FriendsDot />
				</span>
				<span className="max-w-full truncate">{t("More")}</span>
			</button>
		</nav>
	);
}

/**
 * **The mobile “More”**: a sheet with Settings, the tutorial of the current screen and the update
 * (if one is downloaded, its restart button).
 */
export function MoreSheet({
	abierta: isOpen,
	onCerrar: onClose,
	onAjustes: onSettings,
	vista: view,
}: {
	abierta: boolean;
	onCerrar: () => void;
	onAjustes: () => void;
	vista: View;
}) {
	const { t } = useLang();
	const notice = useSettingsNotice();
	return (
		<MenuSheet abierta={isOpen} onCerrar={onClose} titulo={t("More")} sinRelleno>
			<MenuRow
				icono="lucide:settings"
				texto={t("Settings")}
				onClick={onSettings}
				marca={<UpdateDot />}
			/>
			<FriendsRow />
			<MenuRow
				icono="lucide:circle-help"
				texto={t("Tutorial for this screen")}
				onClick={() => useUi.getState().abrirTutorial(view)}
			/>
			{notice && <p className="px-4 py-2 text-xs text-muted-foreground">{notice}</p>}
			<div className="flex px-4 py-2 empty:hidden">
				<UpdateButton />
			</div>
		</MenuSheet>
	);
}

/** The three tabs inside Deck on mobile. */
export type DeckSubtab = "lista" | "hojas" | "exportar";

const SUBTABS: { id: DeckSubtab; texto: string; icono: string }[] = [
	{ id: "lista", texto: markForTranslation("List"), icono: "lucide:list" },
	{ id: "hojas", texto: markForTranslation("Sheets"), icono: "lucide:files" },
	{ id: "exportar", texto: markForTranslation("Export"), icono: "lucide:printer" },
];

/** List, Sheets and Export, under the top bar, on the mobile Deck screen. */
export function DeckTabs({
	valor: value,
	onCambiar: onSelect,
	enCabecera: inHeader = false,
}: {
	valor: DeckSubtab;
	onCambiar: (v: DeckSubtab) => void;
	/** In landscape: inside the header, instead of in one more row. */
	enCabecera?: boolean;
}) {
	const { t } = useLang();
	return (
		<div
			role="tablist"
			aria-label={t("Deck")}
			className={cn(
				"flex shrink-0 bg-background",
				inHeader ? "h-full [&>button]:px-3" : "border-b",
			)}
		>
			{SUBTABS.map((p) => (
				<button
					key={p.id}
					type="button"
					role="tab"
					aria-selected={value === p.id}
					onClick={() => onSelect(p.id)}
					className={cn(
						"flex min-h-11 flex-1 items-center justify-center gap-1.5 border-b-2 text-xs font-medium",
						value === p.id
							? "border-primary text-primary"
							: "border-transparent text-muted-foreground",
					)}
				>
					<Icon icon={p.icono} className="size-4" />
					{t(p.texto)}
				</button>
			))}
		</div>
	);
}
