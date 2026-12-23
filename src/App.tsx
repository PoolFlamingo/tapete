import { CardEditorDialog } from "@/features/card-editor/card-editor-dialog";
import { DecklistPanel } from "@/features/decklist/decklist-panel";
import { TokensDialog } from "@/features/decklist/tokens-dialog";
import { BatchDialog } from "@/features/design/batch-dialog";
import { CollectionsDialog } from "@/features/design/collections-dialog";
import { DesignScreen } from "@/features/design/design-screen";
import { PngDialog } from "@/features/design/png-dialog";
import { ResourcesDialog } from "@/features/design/resources-dialog";
import { ExportPanel } from "@/features/export/export-panel";
import { LibraryScreen } from "@/features/library/library-screen";
import { OwnCardDialog } from "@/features/own-card/own-card-dialog";
import { ReleasedDialog } from "@/features/own-card/released-dialog";
import { MoveToDialog } from "@/features/preview/move-to-dialog";
import { PreviewPane } from "@/features/preview/preview-pane";
import { LiveScanner } from "@/features/recognize/live-scanner";
import { RecognizeDialog } from "@/features/recognize/recognize-dialog";
import { SearchScreen } from "@/features/search/search-screen";
import { SetBrowserDialog } from "@/features/set-browser/set-browser-dialog";
import { SyncThemes } from "@/features/settings/tweakcn-themes";
import { AppShell } from "@/features/shell/app-shell";
import { useAutoUpdate, useUpdateNotices } from "@/features/shell/auto-update";
import { useInitialDeck } from "@/features/shell/use-initial-deck";
import { StatsDialog } from "@/features/stats/stats-dialog";
import { TableScreen } from "@/features/table/table-screen";
import { AddCardDialog } from "@/features/variants/add-card-dialog";
import { BatchLinkDialog } from "@/features/variants/batch-link";
import { LinkDialog } from "@/features/variants/link-dialog";
import { VariantDialog } from "@/features/variants/variant-dialog";

export default function App() {
	useInitialDeck();
	useAutoUpdate();
	useUpdateNotices();
	return (
		<>
			<AppShell
				left={<DecklistPanel />}
				center={<PreviewPane />}
				right={<ExportPanel />}
				library={<LibraryScreen />}
				search={<SearchScreen />}
				design={<DesignScreen />}
				table={<TableScreen />}
			/>
			<AddCardDialog />
			<RecognizeDialog />
			<LiveScanner />
			<VariantDialog />
			<LinkDialog />
			<BatchLinkDialog />
			<CardEditorDialog />
			<MoveToDialog />
			<TokensDialog />
			<OwnCardDialog />
			<ReleasedDialog />
			<SyncThemes />
			<StatsDialog />
			<SetBrowserDialog />
			<CollectionsDialog />
			<ResourcesDialog />
			<BatchDialog />
			<PngDialog />
		</>
	);
}
