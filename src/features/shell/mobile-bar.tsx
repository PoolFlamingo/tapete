import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { MenuRow, MenuSheet } from "@/components/menu-sheet";
import { FriendsDot, FriendsRow } from "@/features/friends/friends-button";
import { cn } from "@/lib/utils";
import { useUi, type View } from "@/stores/ui-store";
import { UpdateButton, UpdateDot, useSettingsNotice } from "./auto-update";

/** The screens that have their own tab at the bottom, in this order. */
export const MOBILE_TABS: { view: View; icon: string; text: string }[] = [
	{ view: "table", icon: "game-icons:crossed-swords", text: markForTranslation("Play") },
	{ view: "library", icon: "lucide:book-open", text: markForTranslation("Library") },
	{ view: "deck", icon: "lucide:layers", text: markForTranslation("Deck") },
	{ view: "design", icon: "lucide:brush", text: markForTranslation("Design") },
	{ view: "search", icon: "lucide:search", text: markForTranslation("Search") },
];

/**
 * **The bottom tab bar (mobile).** Play, Library, Deck, Design, Search and “More”. It respects the
 * bottom safe area with `env(safe-area-inset-bottom)` (`#root` already has it as padding on touch;
 * that is why it is not repeated here) and hides while the keyboard is open (`data-keyboard` on
 * `<html>`, `lib/keyboard.ts`): it takes up room just when it is most needed.
 *
 * `side` (the phone in landscape): a rail on the left instead of a bottom bar. In landscape there
 * are only about 360 dp of height and every stacked row counts.
 */
export function MobileBottomBar({
	view,
	onChange: onSelect,
	onMore,
	mostOpen: moreOpen,
	side = false,
}: {
	view: View;
	onChange: (v: View) => void;
	onMore: () => void;
	mostOpen: boolean;
	side?: boolean;
}) {
	const { t } = useLang();
	const updateNotice = useSettingsNotice();
	return (
		<nav
			aria-label={t("Screens")}
			data-tutorial="tabs"
			className={cn(
				"flex shrink-0 bg-background [[data-keyboard]_&]:hidden",
				side ? "order-first w-16 flex-col border-r" : "border-t",
			)}
		>
			{MOBILE_TABS.map((p) => {
				const active = view === p.view && !moreOpen;
				return (
					<button
						key={p.view}
						type="button"
						aria-current={active ? "page" : undefined}
						onClick={() => onSelect(p.view)}
						className={cn(
							"flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-[11px] font-medium transition-colors duration-200",
							side ? "min-h-0" : "min-h-14",
							active ? "text-primary" : "text-muted-foreground",
						)}
					>
						<Icon icon={p.icon} className="size-5" />
						<span className="max-w-full truncate">{t(p.text)}</span>
					</button>
				);
			})}
			<button
				type="button"
				aria-haspopup="dialog"
				aria-expanded={moreOpen}
				onClick={onMore}
				data-tutorial="settings"
				className={cn(
					"relative flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 px-1 text-[11px] font-medium transition-colors duration-200",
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
	isOpen,
	onClose,
	onSettings,
	view,
}: {
	isOpen: boolean;
	onClose: () => void;
	onSettings: () => void;
	view: View;
}) {
	const { t } = useLang();
	const notice = useSettingsNotice();
	return (
		<MenuSheet isOpen={isOpen} onClose={onClose} title={t("More")} noFill>
			<MenuRow
				icon="lucide:settings"
				text={t("Settings")}
				onClick={onSettings}
				mark={<UpdateDot />}
			/>
			<FriendsRow />
			<MenuRow
				icon="lucide:circle-help"
				text={t("Tutorial for this screen")}
				onClick={() => useUi.getState().openTutorial(view)}
			/>
			{notice && <p className="px-4 py-2 text-xs text-muted-foreground">{notice}</p>}
			<div className="flex px-4 py-2 empty:hidden">
				<UpdateButton />
			</div>
		</MenuSheet>
	);
}

/** The three tabs inside Deck on mobile. */
export type DeckSubtab = "list" | "sheets" | "export";

const SUBTABS: { id: DeckSubtab; text: string; icon: string }[] = [
	{ id: "list", text: markForTranslation("List"), icon: "lucide:list" },
	{ id: "sheets", text: markForTranslation("Sheets"), icon: "lucide:files" },
	{ id: "export", text: markForTranslation("Export"), icon: "lucide:printer" },
];

/** List, Sheets and Export, under the top bar, on the mobile Deck screen. */
export function DeckTabs({
	value,
	onChange: onSelect,
	inHeader = false,
}: {
	value: DeckSubtab;
	onChange: (v: DeckSubtab) => void;
	/** In landscape: inside the header, instead of in one more row. */
	inHeader?: boolean;
}) {
	const { t } = useLang();
	return (
		<div
			role="tablist"
			data-sliding-tabs=""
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
					<Icon icon={p.icon} className="size-4" />
					{t(p.text)}
				</button>
			))}
		</div>
	);
}
