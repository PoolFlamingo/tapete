import { type Channel, invoke } from "@tauri-apps/api/core";
import type { Action } from "@/bindings/Action";
import type { ArchidektImport } from "@/bindings/ArchidektImport";
import type { ArtRef } from "@/bindings/ArtRef";
import type { CacheStats } from "@/bindings/CacheStats";
import type { CalibrationTextsInput } from "@/bindings/CalibrationTextsInput";
import type { CardDesign } from "@/bindings/CardDesign";
import type { CardDetails } from "@/bindings/CardDetails";
import type { CardFilters } from "@/bindings/CardFilters";
import type { CardId } from "@/bindings/CardId";
import type { CardIdentify } from "@/bindings/CardIdentify";
import type { CardMeta } from "@/bindings/CardMeta";
import type { CardOrigin } from "@/bindings/CardOrigin";
import type { CardPage } from "@/bindings/CardPage";
import type { CardRules } from "@/bindings/CardRules";
import type { CardRuling } from "@/bindings/CardRuling";
import type { CardSize } from "@/bindings/CardSize";
import type { CardSourceKind } from "@/bindings/CardSourceKind";
import type { CardSummary } from "@/bindings/CardSummary";
import type { CatalogTheme } from "@/bindings/CatalogTheme";
import type { Collection } from "@/bindings/Collection";
import type { ContactMessage } from "@/bindings/ContactMessage";
import type { Currency } from "@/bindings/Currency";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { DeckDetails } from "@/bindings/DeckDetails";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { DeckHistory } from "@/bindings/DeckHistory";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckStats } from "@/bindings/DeckStats";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { DesignDraft } from "@/bindings/DesignDraft";
import type { DesignLang } from "@/bindings/DesignLang";
import type { DesignWarning } from "@/bindings/DesignWarning";
import type { DiceLook } from "@/bindings/DiceLook";
import type { DiceLookView } from "@/bindings/DiceLookView";
import type { DownloadablePackInfo } from "@/bindings/DownloadablePackInfo";
import type { ExportEstimate } from "@/bindings/ExportEstimate";
import type { FaceImage } from "@/bindings/FaceImage";
import type { FolderKind } from "@/bindings/FolderKind";
import type { FontInfo } from "@/bindings/FontInfo";
import type { Format } from "@/bindings/Format";
import type { FreeFont } from "@/bindings/FreeFont";
import type { FriendMessage } from "@/bindings/FriendMessage";
import type { FriendsState } from "@/bindings/FriendsState";
import type { GameList } from "@/bindings/GameList";
import type { GameSummary } from "@/bindings/GameSummary";
import type { GcReport } from "@/bindings/GcReport";
import type { GeneralHistory } from "@/bindings/GeneralHistory";
import type { IconCollection } from "@/bindings/IconCollection";
import type { IconColorsHex } from "@/bindings/IconColorsHex";
import type { IconData } from "@/bindings/IconData";
import type { IdentifyRequest } from "@/bindings/IdentifyRequest";
import type { Identity } from "@/bindings/Identity";
import type { ImportedPackage } from "@/bindings/ImportedPackage";
import type { IncomingLink } from "@/bindings/IncomingLink";
import type { InstalledTheme } from "@/bindings/InstalledTheme";
import type { JoinRequest } from "@/bindings/JoinRequest";
import type { LanguageNamesInfo } from "@/bindings/LanguageNamesInfo";
import type { LayerInfo } from "@/bindings/LayerInfo";
import type { LayoutSummary } from "@/bindings/LayoutSummary";
import type { ListCard } from "@/bindings/ListCard";
import type { ListFormat } from "@/bindings/ListFormat";
import type { ListPrices } from "@/bindings/ListPrices";
import type { ListWarning } from "@/bindings/ListWarning";
import type { MatchView } from "@/bindings/MatchView";
import type { MissingLine } from "@/bindings/MissingLine";
import type { MissingPack } from "@/bindings/MissingPack";
import type { MyStatus } from "@/bindings/MyStatus";
import type { NearbyDevice } from "@/bindings/NearbyDevice";
import type { NetState } from "@/bindings/NetState";
import type { NewEffect } from "@/bindings/NewEffect";
import type { NoticeTexts } from "@/bindings/NoticeTexts";
import type { OriginalInfo } from "@/bindings/OriginalInfo";
import type { OwnName } from "@/bindings/OwnName";
import type { OwnPaint } from "@/bindings/OwnPaint";
import type { OwnSheet } from "@/bindings/OwnSheet";
import type { OwnSummary } from "@/bindings/OwnSummary";
import type { PackageInfo } from "@/bindings/PackageInfo";
import type { PackageMode } from "@/bindings/PackageMode";
import type { PackInfo } from "@/bindings/PackInfo";
import type { PagePlan } from "@/bindings/PagePlan";
import type { ParsedDecklist } from "@/bindings/ParsedDecklist";
import type { Platform } from "@/bindings/Platform";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Playmat } from "@/bindings/Playmat";
import type { PlaymatLook } from "@/bindings/PlaymatLook";
import type { PlaymatSource } from "@/bindings/PlaymatSource";
import type { Preset } from "@/bindings/Preset";
import type { PresetKind } from "@/bindings/PresetKind";
import type { PriceBasis } from "@/bindings/PriceBasis";
import type { PriceOptions } from "@/bindings/PriceOptions";
import type { PrintSettings } from "@/bindings/PrintSettings";
import type { ReadPackage } from "@/bindings/ReadPackage";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { RecognizedCard } from "@/bindings/RecognizedCard";
import type { RejoinInfo } from "@/bindings/RejoinInfo";
import type { ReleasedCard } from "@/bindings/ReleasedCard";
import type { ReplayView } from "@/bindings/ReplayView";
import type { ResolveOptions } from "@/bindings/ResolveOptions";
import type { SaveResult } from "@/bindings/SaveResult";
import type { ScannerState } from "@/bindings/ScannerState";
import type { SealStyle } from "@/bindings/SealStyle";
import type { SenderState } from "@/bindings/SenderState";
import type { SendResult } from "@/bindings/SendResult";
import type { SetInfo } from "@/bindings/SetInfo";
import type { SuggestedToken } from "@/bindings/SuggestedToken";
import type { Suggestion } from "@/bindings/Suggestion";
import type { SymbolsInfo } from "@/bindings/SymbolsInfo";
import type { TableConfig } from "@/bindings/TableConfig";
import type { TableMessage } from "@/bindings/TableMessage";
import type { TableState } from "@/bindings/TableState";
import type { TableView } from "@/bindings/TableView";
import type { Tag } from "@/bindings/Tag";
import type { TokenSource } from "@/bindings/TokenSource";
import type { TokenSpec } from "@/bindings/TokenSpec";
import type { TransferChoice } from "@/bindings/TransferChoice";
import type { TransferDecision } from "@/bindings/TransferDecision";
import type { TransferResolution } from "@/bindings/TransferResolution";
import type { TransferTarget } from "@/bindings/TransferTarget";
import type { TrayTexts } from "@/bindings/TrayTexts";
import type { UpdateInfo } from "@/bindings/UpdateInfo";
import type { UpdateStatus } from "@/bindings/UpdateStatus";

/**
 * **The only door to Rust.** Each command in `src-tauri/src/commands/` has its signature
 * here: the name, what it receives and what it returns. A screen never calls `invoke`
 * directly; that way the compiler checks that the name and types match what Rust registers.
 *
 * Errors arrive as is (an `AppError` `{ code, params }`) and are translated with
 * `useLang().mensaje(e)`.
 */
export interface Commands {
	ping: { args: Record<string, never>; result: string };
	ping_error: { args: Record<string, never>; result: null };
	app_platform: { args: Record<string, never>; result: Platform };
	app_exit: { args: Record<string, never>; result: null };
	app_close_seen: { args: Record<string, never>; result: null };
	support_open: { args: { lang: string }; result: null };
	contact_send: { args: { message: ContactMessage }; result: null };
	usage_start: { args: { language: string }; result: null };
	usage_count: { args: Record<string, never>; result: boolean };
	usage_count_set: { args: { enabled: boolean }; result: null };
	app_icon: { args: { colors: IconColorsHex }; result: null };
	tray_set: { args: { texts: TrayTexts | null }; result: null };
	tray_hide: { args: Record<string, never>; result: boolean };
	tray_show: { args: Record<string, never>; result: null };
	tray_available: { args: Record<string, never>; result: boolean };
	app_fullscreen: { args: { enabled: boolean }; result: null };
	app_share_text: { args: { text: string }; result: null };
	update_status: { args: Record<string, never>; result: UpdateStatus };
	update_check: { args: Record<string, never>; result: UpdateInfo | null };
	update_download: { args: { version: string }; result: null };
	update_install: { args: { version: string }; result: null };
	update_open_release: { args: Record<string, never>; result: null };
	parse_decklist: { args: { text: string }; result: ParsedDecklist };
	compute_page_plan: { args: { deck: Deck }; result: PagePlan };
	deck_list: { args: Record<string, never>; result: DeckSummary[] };
	deck_create: { args: { name: string }; result: Deck };
	deck_open: { args: { id: string }; result: Deck };
	deck_save: { args: { deck: Deck }; result: SaveResult };
	deck_rename: { args: { id: string; name: string }; result: null };
	deck_duplicate: { args: { id: string; name: string }; result: Deck };
	deck_delete: { args: { id: string }; result: null };
	deck_peek: { args: { id: string }; result: Deck };
	/** `basis`: the printing the price is on (the cheapest if not given). */
	deck_details: { args: { ids: string[]; basis?: PriceBasis }; result: DeckDetails[] };
	/** Queues the prices the library lacks; how many. They arrive with `prices://updated`. */
	deck_prices_warm: { args: { basis: PriceBasis; currency: Currency }; result: number };
	tag_list: { args: Record<string, never>; result: Tag[] };
	tag_create: { args: { name: string; color: string }; result: Tag };
	tag_update: { args: { id: string; name: string; color: string }; result: Tag };
	tag_icon_set: { args: { id: string; icon: string | null }; result: null };
	tag_delete: { args: { id: string }; result: null };
	deck_tags_set: { args: { decks: string[]; add: string[]; remove: string[] }; result: null };
	deck_pin: { args: { decks: string[]; pinned: boolean }; result: null };
	deck_notes_set: { args: { id: string; notes: string }; result: null };
	deck_cover_set: { args: { id: string; card: string | null }; result: null };
	deck_lang_set: { args: { decks: string[]; lang: string | null }; result: null };
	deck_kind_set: { args: { decks: string[]; kind: DeckKind | null }; result: null };
	deck_experimental_set: { args: { decks: string[]; experimental: boolean }; result: null };
	deck_experimental_get: { args: { id: string }; result: boolean };
	deck_missing_names: { args: { deck: string }; result: string[] };
	own_card_parse: { args: { text: string }; result: OwnSheet };
	own_card_read_image: { args: { blob: string }; result: OwnSheet };
	own_card_sheet: { args: { card: DeckCard }; result: OwnSheet };
	own_card_summary: { args: { sheet: OwnSheet }; result: OwnSummary };
	own_card_create: {
		args: { sheet: OwnSheet; copies: number; paint: OwnPaint };
		result: DeckCard[];
	};
	own_cards_from_list: { args: { names: OwnName[]; paint: OwnPaint }; result: DeckCard[] };
	own_card_write: {
		args: { cards: DeckCard[]; sheet: OwnSheet; paint: OwnPaint };
		result: DeckCard[];
	};
	own_cards_released: { args: { names: string[] }; result: ReleasedCard[] };
	own_card_release: {
		args: { cards: DeckCard[]; scryfallId: string; lang: DesignLang };
		result: DeckCard[];
	};
	deck_kind_get: { args: { id: string }; result: DeckKind | null };
	blob_import_files: { args: { paths: string[] }; result: FaceImage[] };
	blob_generic_back: { args: Record<string, never>; result: FaceImage };
	blob_gc: { args: Record<string, never>; result: GcReport };
	app_setting_get: { args: { key: string }; result: string | null };
	app_setting_set: { args: { key: string; value: string }; result: null };
	cards_sharpen: { args: { ids: string[] }; result: number };
	resolve_decklist: { args: { list: ParsedDecklist; options: ResolveOptions }; result: number };
	job_cancel: { args: { jobId: number }; result: boolean };
	card_autocomplete: { args: { q: string }; result: string[] };
	card_search: {
		args: { q: string; lang: string | null; highresOnly: boolean };
		result: CardSummary[];
	};
	card_prints: {
		/** `like`: the Scryfall id of one of them; those of the same card come first. */
		args: { name: string; lang: string | null; highresOnly: boolean; like: string | null };
		result: CardSummary[];
	};
	search_cards_page: { args: { filters: CardFilters; page: number }; result: CardPage };
	search_card_details: { args: { id: string }; result: CardDetails };
	search_card_rulings: { args: { id: string }; result: CardRuling[] };
	card_fetch: { args: { scryfallId: string }; result: DeckCard };
	card_fetch_external: { args: { source: CardSourceKind; id: string }; result: DeckCard };
	deck_tokens_detect: { args: { cards: DeckCard[] }; result: SuggestedToken[] };
	sets_list: { args: Record<string, never>; result: SetInfo[] };
	set_cards: { args: { code: string; typeFilter: string | null }; result: CardSummary[] };
	import_archidekt: { args: { url: string; includeSideboard: boolean }; result: ArchidektImport };
	arrange_cards: { args: { cards: DeckCard[] }; result: string[] };
	folder_remember: { args: { kind: FolderKind; path: string }; result: null };
	folder_initial: { args: { kind: FolderKind; name: string | null }; result: string | null };
	deck_stats: {
		args: {
			cards: DeckCard[];
			kind: DeckKind | null;
			list: GameList | null;
			prices: PriceOptions;
			combos: import("@/bindings/CombosOptions").CombosOptions;
		};
		result: DeckStats;
	};
	/** How the deck plays, with what is already saved (it plays it a thousand times). */
	deck_bracket_report: {
		args: { cards: DeckCard[]; list: GameList | null; deck: string | null };
		result: import("@/bindings/BracketReport").BracketReport | null;
	};
	combo_dismiss: { args: { deck: string; combo: string; dismissed: boolean }; result: null };
	/** Opens its page on Commander Spellbook (`null`: the home page). */
	combo_open: { args: { combo: string | null }; result: null };
	combos_online: { args: Record<string, never>; result: boolean };
	combos_online_set: { args: { online: boolean }; result: null };
	deck_list_prices: {
		args: {
			deck: string;
			lists: GameList[];
			prices: PriceOptions;
		};
		result: ListPrices[];
	};
	ocr_ready: { args: Record<string, never>; result: boolean };
	card_identify: {
		args: { blob: string; hint: string | null; ocr: boolean; currency: Currency };
		result: CardIdentify;
	};
	card_link: { args: { scryfallId: string }; result: CardMeta };
	card_export_image: {
		args: {
			card: DeckCard;
			back: boolean;
			settings: PrintSettings;
			deckBack: FaceImage | null;
			path: string;
		};
		result: string;
	};
	card_link_external: { args: { source: CardSourceKind; id: string }; result: CardMeta };
	identify_batch: {
		args: { items: IdentifyRequest[]; ocr: boolean; currency: Currency };
		result: number;
	};
	recognize_photo: { args: { path: string }; result: RecognizedCard };
	recognize_live_open: { args: { channel: Channel<ScannerState> }; result: null };
	recognize_live_close: { args: Record<string, never>; result: null };
	recognize_live_torch: { args: { enabled: boolean }; result: boolean };
	design_draft: {
		args: { card: DeckCard; used: string[]; collection: string | null; lang: DesignLang };
		result: DesignDraft;
	};
	collection_list: { args: Record<string, never>; result: Collection[] };
	collection_save: { args: { collection: Collection }; result: Collection };
	collection_delete: { args: { id: string }; result: null };
	fonts_list: { args: Record<string, never>; result: FontInfo[] };
	font_import: { args: { path: string }; result: FontInfo };
	font_remove: { args: { id: string }; result: null };
	packs_list: { args: Record<string, never>; result: PackInfo[] };
	pack_import: { args: { path: string }; result: PackInfo };
	pack_remove: { args: { id: string }; result: null };
	fonts_free_list: { args: Record<string, never>; result: FreeFont[] };
	font_free_download: { args: { id: string }; result: FreeFont };
	original_info: { args: Record<string, never>; result: OriginalInfo };
	original_download: { args: Record<string, never>; result: PackInfo };
	packs_downloadable_list: { args: Record<string, never>; result: DownloadablePackInfo[] };
	packs_missing: { args: { deckId: string }; result: MissingPack[] };
	pack_downloadable_download: { args: { id: string }; result: PackInfo };
	pack_extra_use: { args: { id: string; path: string }; result: FaceImage };
	names_index_info: { args: Record<string, never>; result: LanguageNamesInfo };
	names_index_download: { args: Record<string, never>; result: LanguageNamesInfo };
	names_index_remove: { args: Record<string, never>; result: null };
	themes_catalog: { args: Record<string, never>; result: CatalogTheme[] };
	theme_fetch: { args: { id: string }; result: CatalogTheme };
	theme_install: { args: { id: string }; result: InstalledTheme };
	themes_installed: { args: Record<string, never>; result: InstalledTheme[] };
	theme_remove: { args: { id: string }; result: null };
	themes_open_community: { args: Record<string, never>; result: null };
	symbols_status: { args: { refresh: boolean }; result: SymbolsInfo };
	design_register: {
		args: { design: CardDesign; face: number; lang: DesignLang };
		result: string;
	};
	design_overlay: {
		args: { design: CardDesign; face: number; lang: DesignLang; width: number };
		result: LayerInfo | null;
	};
	design_fit_report: { args: { design: CardDesign; lang: DesignLang }; result: DesignWarning[] };
	design_drafts_for_deck: {
		args: { cards: DeckCard[]; used: string[]; collection: string | null; lang: DesignLang };
		result: number;
	};
	design_complete_lang: { args: { cards: DeckCard[]; lang: DesignLang }; result: number };
	design_export_png: {
		args: {
			cards: DeckCard[];
			folder: string;
			cardSize: CardSize;
			dpi: number;
			langs: DesignLang[];
			seal: SealStyle | null;
		};
		result: number;
	};
	design_suggest_translation: {
		args: { design: CardDesign; face: number; lang: DesignLang };
		result: Suggestion;
	};
	design_structure: {
		args: { design: CardDesign; face: number; lang: DesignLang };
		result: LayoutSummary;
	};
	design_save: {
		args: { card: DeckCard; design: CardDesign; lang: DesignLang };
		result: DeckCard;
	};
	design_remove: { args: { card: DeckCard }; result: DeckCard };
	design_rerender: { args: { cards: DeckCard[]; lang: DesignLang }; result: DeckCard[] };
	design_renumber: { args: { cards: DeckCard[]; lang: DesignLang }; result: DeckCard[] };
	art_from_clipboard: { args: Record<string, never>; result: ArtRef | null };
	art_from_blob: { args: { blob: string }; result: ArtRef };
	art_from_scryfall: { args: { scryfallId: string; face: number }; result: ArtRef };
	art_from_card: {
		args: { blob: string; x: number; y: number; w: number; h: number };
		result: ArtRef;
	};
	export_pdf: { args: { deck: Deck; path: string; zip?: boolean; lang?: string }; result: number };
	export_estimate: { args: { deck: Deck }; result: ExportEstimate };
	export_calibration: {
		args: { settings: PrintSettings; path: string; texts: CalibrationTextsInput };
		result: string;
	};
	export_cancel: { args: { jobId: number }; result: boolean };
	export_open: { args: { path: string }; result: null };
	export_reveal: { args: { path: string }; result: null };
	cache_stats: { args: Record<string, never>; result: CacheStats };
	cache_clear: { args: Record<string, never>; result: CacheStats };
	deck_export_package: { args: { id: string; path: string }; result: number };
	deck_list_text: { args: { deck: Deck; format: ListFormat }; result: string };
	deck_list_save: { args: { deck: Deck; format: ListFormat; path: string }; result: null };
	deck_import_package: { args: { path: string }; result: Deck };
	transfer_receive_open: { args: Record<string, never>; result: ReceiverState };
	transfer_receive_state: { args: Record<string, never>; result: ReceiverState | null };
	transfer_receive_close: { args: Record<string, never>; result: null };
	transfer_share_code: { args: { text: string }; result: null };
	transfer_answer_request: { args: { accept: boolean }; result: null };
	transfer_respond: { args: { decisions: TransferDecision[] }; result: null };
	transfer_receive_cancel: { args: Record<string, never>; result: null };
	transfer_nearby_search: { args: Record<string, never>; result: NearbyDevice[] };
	transfer_nearby_stop: { args: Record<string, never>; result: null };
	transfer_code_check: { args: { text: string }; result: null };
	transfer_send: {
		args: { destination: TransferTarget; decks: string[]; mode: PackageMode };
		result: null;
	};
	transfer_send_cancel: { args: Record<string, never>; result: null };
	transfer_sender_state: { args: Record<string, never>; result: SenderState | null };
	transfer_sender_forget: { args: Record<string, never>; result: null };
	transfer_complete: { args: { deckId: string }; result: number };
	deck_package_info: { args: { id: string }; result: PackageInfo };
	deck_package_save: {
		args: { id: string; path: string; mode: PackageMode };
		result: number;
	};
	deck_package_share: { args: { id: string; mode: PackageMode }; result: null };
	transfer_name: { args: Record<string, never>; result: string };
	transfer_name_set: { args: { name: string }; result: string };
	optimize_decks: {
		args: Record<string, never>;
		result: import("@/bindings/OptimizableDeck").OptimizableDeck[];
	};
	optimize_estimate: {
		args: { ids: string[] };
		result: import("@/bindings/OptimizeEstimate").OptimizeEstimate;
	};
	optimize_start: { args: { ids: string[] }; result: number };
	package_read: { args: { path: string }; result: ReadPackage };
	package_import: {
		args: { path: string; choice: TransferChoice; resolution: TransferResolution | null };
		result: ImportedPackage;
	};
	preset_list: { args: { kind: PresetKind }; result: Preset[] };
	preset_save: { args: { kind: PresetKind; name: string; json: string }; result: Preset };
	preset_delete: { args: { id: string }; result: null };
	table_start: { args: { config: TableConfig }; result: number };
	table_resume: { args: Record<string, never>; result: number };
	deep_link_pending: { args: Record<string, never>; result: IncomingLink | null };
	deck_file_pending: { args: Record<string, never>; result: string | null };
	file_share: { args: { path: string }; result: null };
	file_temp: { args: { name: string }; result: string };
	deep_link_invitation: { args: { code: string }; result: string };
	deep_link_friend: { args: { code: string }; result: string | null };
	net_kick: { args: { player: number }; result: null };
	table_state: { args: Record<string, never>; result: TableState };
	table_subscribe: { args: { channel: Channel<TableMessage> }; result: null };
	table_view: { args: Record<string, never>; result: TableView };
	table_view_as: { args: { player: PlayerId }; result: null };
	table_match: { args: Record<string, never>; result: MatchView };
	table_summary: { args: Record<string, never>; result: GameSummary };
	deck_games: { args: { deck: string }; result: DeckHistory };
	all_games: { args: { limit: number; from: number }; result: GeneralHistory };
	game_delete: { args: { id: string }; result: null };
	replay_open: { args: { id: string }; result: ReplayView };
	replay_current: { args: Record<string, never>; result: ReplayView };
	replay_missing_images: { args: Record<string, never>; result: string[] };
	replay_seek: { args: { pos: number; asPlayer: PlayerId | null }; result: ReplayView };
	replay_leave: { args: Record<string, never>; result: null };
	table_change_deck: {
		args: { player: PlayerId; deckId: string; list: string | null };
		result: number;
	};
	table_next_game: { args: Record<string, never>; result: null };
	table_action: { args: { action: Action; asPlayer: PlayerId | null }; result: null };
	table_effect_reach: {
		args: { effect: NewEffect; player: PlayerId; editing: number | null };
		result: CardId[];
	};
	table_subtypes: { args: { lang: DesignLang }; result: [string, string | null][] };
	table_save: { args: Record<string, never>; result: null };
	table_leave: { args: { save: boolean }; result: null };
	table_card_info: { args: { card: CardId }; result: CardRules };
	table_scryfall_origin: { args: { scryfallId: string }; result: CardOrigin };
	table_jace_for: { args: { player: PlayerId; loyalty: number }; result: TokenSource };
	table_token_for: { args: { token: TokenSpec; player: PlayerId }; result: TokenSource };
	table_originals: { args: { ids: string[]; language: string }; result: null };
	table_sparring_card: { args: { name: string }; result: CardOrigin };
	table_playmat_get: { args: { deck: string | null }; result: Playmat | null };
	table_playmat_set: {
		args: { deck: string | null; origin: PlaymatSource | null; look: PlaymatLook };
		result: Playmat | null;
	};
	table_playmat_settings: {
		args: { deck: string | null; look: PlaymatLook };
		result: null;
	};
	table_playmat_in_game: { args: { deck: string }; result: null };
	table_dice_get: { args: Record<string, never>; result: DiceLookView };
	table_dice_set: { args: { look: DiceLook }; result: DiceLookView };
	table_dice_image: { args: { path: string | null }; result: DiceLookView };
	net_identity: { args: Record<string, never>; result: Identity };
	net_identity_set: { args: { nickname: string; avatar: string | null }; result: Identity };
	net_identity_export: { args: { path: string }; result: null };
	net_identity_import: { args: { path: string }; result: Identity };
	net_state: { args: Record<string, never>; result: NetState };
	net_create: { args: { nickname: string; deck: string | null }; result: string };
	net_join: { args: { request: JoinRequest }; result: number };
	net_nickname: { args: { nickname: string }; result: null };
	net_host_deck: { args: { deckId: string | null }; result: null };
	net_deck: {
		args: { deckId: string; list: string | null; format: Format };
		result: number;
	};
	net_rejoin_info: { args: Record<string, never>; result: RejoinInfo | null };
	net_rejoin_forget: { args: Record<string, never>; result: null };
	net_rejoin: { args: Record<string, never>; result: number };
	net_start: { args: { config: TableConfig; guests: number[] }; result: number };
	net_leave: { args: Record<string, never>; result: null };
	table_ghost: {
		args: { board: PlayerId; card: CardId | null; more: CardId[]; x: number; y: number };
		result: null;
	};
	table_signal: { args: { card: CardId | null; a: PlayerId | null }; result: null };
	table_lists: { args: { deck: string }; result: DeckGameLists };
	table_list_cards: { args: { deck: string; unidentified: boolean }; result: ListCard[] };
	deck_missing_note: {
		args: { deck: string; lines: MissingLine[]; replace: boolean };
		result: null;
	};
	table_list_check: {
		args: { deck: string; format: Format; list: GameList; unidentified: boolean };
		result: ListWarning[];
	};
	table_list_save: { args: { deck: string; list: GameList }; result: GameList };
	table_list_delete: { args: { deck: string; id: string }; result: null };
	icons_collections: { args: Record<string, never>; result: IconCollection[] };
	icons_names: { args: { prefix: string }; result: string[] };
	icons_search: { args: { text: string }; result: string[] };
	icons_data: { args: { ids: string[] }; result: Record<string, IconData> };
	icons_choose: { args: { id: string }; result: IconData };
	friends_state: { args: Record<string, never>; result: FriendsState };
	friends_enable: { args: Record<string, never>; result: FriendsState };
	friends_disable: {
		args: { deleteServer: boolean; deleteLocal: boolean };
		result: FriendsState;
	};
	friends_sync: { args: Record<string, never>; result: FriendsState };
	friends_request: { args: { code: string }; result: string };
	friends_respond: { args: { id: string; accept: boolean }; result: null };
	friends_remove: { args: { key: string }; result: null };
	friends_block: { args: { key: string; block: boolean }; result: null };
	friends_report: {
		args: { key: string; reason: string; note: string | null };
		result: null;
	};
	friends_new_code: { args: Record<string, never>; result: string };
	friends_send: { args: { key: string; text: string }; result: SendResult };
	friends_invite: { args: { key: string; code: string }; result: SendResult };
	friends_retry: { args: { id: number }; result: SendResult };
	friends_conversation: { args: { key: string; before: number | null }; result: FriendMessage[] };
	friends_mark_read: { args: { key: string }; result: null };
	friends_verify: { args: { key: string; verified: boolean }; result: null };
	friends_pace: { args: { chatOpen: boolean }; result: null };
	friends_personal: {
		args: { key: string; alias: string; note: string };
		result: FriendsState;
	};
	friends_status_set: { args: { status: MyStatus }; result: FriendsState };
	friends_activity: { args: Record<string, never>; result: null };
	friends_typing: { args: { key: string }; result: null };
	friends_texts: { args: { texts: NoticeTexts }; result: null };
	friends_privacy: { args: { lang: string }; result: null };
	friends_qr: { args: Record<string, never>; result: string | null };
}

export function call<C extends keyof Commands>(
	cmd: C,
	args?: Commands[C]["args"],
): Promise<Commands[C]["result"]> {
	return invoke<Commands[C]["result"]>(cmd, args);
}

/** The events Rust emits, with their payload. */
export interface Events {
	"resolve://progress": import("@/bindings/ResolveProgressEvent").ResolveProgressEvent;
	"resolve://done": import("@/bindings/ResolveDoneEvent").ResolveDoneEvent;
	"sharpen://done": import("@/bindings/SharpenDoneEvent").SharpenDoneEvent;
	"lifecycle://pause": null;
	"lifecycle://resume": null;
	"export://progress": import("@/bindings/ExportProgressEvent").ExportProgressEvent;
	"export://done": import("@/bindings/ExportDoneEvent").ExportDoneEvent;
	"identify://progress": import("@/bindings/IdentifyProgressEvent").IdentifyProgressEvent;
	"identify://done": import("@/bindings/IdentifyDoneEvent").IdentifyDoneEvent;
	"design://progress": import("@/bindings/DesignProgressEvent").DesignProgressEvent;
	"design://done": import("@/bindings/DesignDoneEvent").DesignDoneEvent;
	"designlang://progress": import("@/bindings/DesignProgressEvent").DesignProgressEvent;
	"designlang://done": import("@/bindings/DesignDoneEvent").DesignDoneEvent;
	"designpng://progress": import("@/bindings/DesignPngProgressEvent").DesignPngProgressEvent;
	"designpng://done": import("@/bindings/DesignPngDoneEvent").DesignPngDoneEvent;
	"original://progress": import("@/bindings/OriginalProgressEvent").OriginalProgressEvent;
	"packs://progress": import("@/bindings/PackDownloadProgressEvent").PackDownloadProgressEvent;
	"names://progress": import("@/bindings/NamesProgressEvent").NamesProgressEvent;
	"update://progress": import("@/bindings/UpdateProgressEvent").UpdateProgressEvent;
	"deck-file://opened": string;
	"table://progress": import("@/bindings/TableProgressEvent").TableProgressEvent;
	"table://done": import("@/bindings/TableDoneEvent").TableDoneEvent;
	"transfer://receiver": ReceiverState;
	"transfer://sender": SenderState;
	"transfer://nearby": NearbyDevice[];
	"transfer://images-progress": import("@/bindings/ImagesProgress").ImagesProgress;
	"transfer://images-done": import("@/bindings/ImagesDone").ImagesDone;
	"optimize://progress": import("@/bindings/OptimizeProgress").OptimizeProgress;
	"optimize://done": import("@/bindings/OptimizeDone").OptimizeDone;
	"link://incoming": IncomingLink;
	/** A tab chosen in the tray menu (the window is already shown). */
	"tray://view": import("@/bindings/TrayView").TrayView;
	/** “Exit” in the tray menu: save, ask if something would be lost, and close for good. */
	"tray://exit": null;
	"friends://state": FriendsState;
	/** The keys of the friends who wrote something new. */
	"friends://messages": string[];
	/** A friend is typing (their key), via `/events`. */
	"friends://typing": string;
	/** The background queue saved prices on another printing (`scryfall/price_queue.rs`). */
	"prices://updated": import("@/bindings/PricesUpdated").PricesUpdated;
	/** The weekly lists behind the Commander brackets changed (`scryfall/bracket_lists.rs`). */
	"brackets://updated": null;
	/** The background queue saved the combos of a deck, or could not get them (`combos/queue.rs`). */
	"combos://updated": import("@/bindings/CombosUpdated").CombosUpdated;
}

/** Listens to a Rust event. Returns the function that stops listening. */
export async function on<E extends keyof Events>(
	eventName: E,
	f: (payload: Events[E]) => void,
): Promise<() => void> {
	const { listen } = await import("@tauri-apps/api/event");
	return listen<Events[E]>(eventName, (e) => f(e.payload));
}
