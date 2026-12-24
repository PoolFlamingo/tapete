import "@/lib/storage-keys";
import React from "react";
import ReactDOM from "react-dom/client";
import { ErrorBoundary } from "@/components/error-boundary";
import { LanguageProvider, readLanguage } from "@/components/language-provider";
import { NativeTooltips } from "@/components/native-tooltips";
import { SlidingTabs } from "@/components/sliding-tabs";
import { SmoothScrollClient } from "@/components/smooth-scroll-client";
import { ThemeProvider } from "@/components/theme-provider";
import { TouchLabels } from "@/components/touch-labels";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { FirstUpdateGate } from "@/features/shell/first-update";
import { loadDictionary } from "@/i18n/load";
import { initWindow } from "@/lib/app-window";
import { bindBack } from "@/lib/back";
import { currentFormFactor } from "@/lib/form-factor";
import { applyThemeBeforeMount } from "@/lib/initial-theme";
import { prepareInstalledThemes } from "@/lib/installed-themes";
import { call } from "@/lib/ipc";
import { hookLifecycle } from "@/lib/lifecycle";
import { startLiveIcon } from "@/lib/live-icon";
import { upgradePanelLayouts } from "@/lib/stored-prefs";
import App from "./App";
import "./index.css";

// In production the webview's context menu (Reload, Inspect) does not appear where the app
// does not put one of its own. It goes in bubble phase and looking at `defaultPrevented`: if a
// card opened our menu (Radix already cancelled the event), it is left alone.
if (!import.meta.env.DEV) {
	// touch: opens nothing by itself; each place's menu comes out with the long press (`lib/long-press.ts`)
	window.addEventListener("contextmenu", (e) => {
		if (!e.defaultPrevented) e.preventDefault();
	});
}

// Panel sizes saved by 4.1 under its panel ids.
upgradePanelLayouts([
	"tapete.paneles",
	"tapete.paneles-tableta",
	"tapete.panel-lista",
	"tapete.paneles.disenar",
	"tapete.paneles.disenar2",
]);
// Before mounting: the `ThemeProvider` only accepts a theme that is in `THEMES`.
prepareInstalledThemes();
// And the theme already on `<html>`: the window is shown right away and the first paint has
// to come out with its colours, not the default light ones.
applyThemeBeforeMount();

const root = document.getElementById("root");
if (!root) throw new Error("The #root element is missing in index.html");

// The window starts hidden and with a dark background (`tauri.conf.json`). It is shown now,
// without waiting for it to paint: WebKitGTK gives no frames (`requestAnimationFrame`) to a
// hidden window and then it appeared after 3 seconds. There is no white flash because the
// theme is already set (`applyThemeBeforeMount`). Rust also shows it when the page loads.
function showWindow() {
	import("@tauri-apps/api/window")
		.then(({ getCurrentWindow }) => getCurrentWindow().show())
		.catch(() => {});
}

// The form factor on <html> (`data-form-factor`, `data-touch`) before the first paint, and
// Android's “back” button, which only exists there.
currentFormFactor();
call("app_platform")
	.then((p) => {
		// Desktop: F11 and the full-screen window controls.
		if (p === "desktop") {
			initWindow();
			// The app icon (window, shortcuts, Dock), in the theme's colour.
			startLiveIcon();
		}
		if (p !== "android" && p !== "ios") return;
		hookLifecycle();
		if (p === "android") return bindBack();
	})
	.catch(() => {});

function mount(root: HTMLElement) {
	ReactDOM.createRoot(root).render(
		<React.StrictMode>
			{/* A render error must never leave the window blank. */}
			<ErrorBoundary>
				<LanguageProvider>
					<ThemeProvider>
						<SmoothScrollClient />
						<TooltipProvider>
							{/* Freshly installed on Windows, it updates itself before opening. */}
							<FirstUpdateGate>
								<App />
							</FirstUpdateGate>
							<Toaster position="bottom-right" />
							{/* No native `title` ever gets painted: it becomes the house Tooltip. */}
							<NativeTooltips />
							{/* On touch, long-pressing an icon button shows its name. */}
							<TouchLabels />
							{/* The highlight of the chosen tab slides from the previous one, in all of them. */}
							<SlidingTabs />
						</TooltipProvider>
					</ThemeProvider>
				</LanguageProvider>
			</ErrorBoundary>
		</React.StrictMode>,
	);
}

// The chosen language's dictionary before the first paint (English is already in the bundle):
// that way the app does not show for an instant in another language. If it does not load, it
// mounts anyway and the texts fall back to English.
void loadDictionary(readLanguage()).finally(() => mount(root));
showWindow();
