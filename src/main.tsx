import React from "react";
import ReactDOM from "react-dom/client";
import { ErrorBoundary } from "@/components/error-boundary";
import { LanguageProvider, readLanguage } from "@/components/language-provider";
import { NativeTooltips } from "@/components/native-tooltips";
import { SmoothScrollClient } from "@/components/smooth-scroll-client";
import { ThemeProvider } from "@/components/theme-provider";
import { TouchLabels } from "@/components/touch-labels";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { loadDictionary } from "@/i18n/load";
import { initWindow } from "@/lib/app-window";
import { bindBack } from "@/lib/back";
import { currentFormFactor } from "@/lib/form-factor";
import { applyThemeBeforeMount } from "@/lib/initial-theme";
import { prepareInstalledThemes } from "@/lib/installed-themes";
import { call } from "@/lib/ipc";
import { hookLifecycle } from "@/lib/lifecycle";
import { startLiveIcon } from "@/lib/live-icon";
import App from "./App";
import "./index.css";

// En producción no sale el menú contextual del WebView (Recargar, Inspeccionar)
// donde la app no pone uno propio. Va en burbuja y mirando `defaultPrevented`:
// si una carta abrió nuestro menú (Radix ya canceló el evento), no se toca.
if (!import.meta.env.DEV) {
	// táctil: no abre nada por sí mismo; el menú de cada sitio sale con la pulsación larga (`lib/pulsacion-larga.ts`)
	window.addEventListener("contextmenu", (e) => {
		if (!e.defaultPrevented) e.preventDefault();
	});
}

// Antes de montar: el `ThemeProvider` solo acepta un tema que esté en `THEMES`.
prepareInstalledThemes();
// Y el tema ya puesto en `<html>`: la ventana se enseña enseguida y el primer
// pintado tiene que salir con sus colores, no con los claros por defecto.
applyThemeBeforeMount();

const root = document.getElementById("root");
if (!root) throw new Error("Falta el elemento #root en index.html");

// La ventana arranca oculta y con fondo oscuro (`tauri.conf.json`). Se enseña
// ya, sin esperar a que pinte: WebKitGTK no da fotogramas
// (`requestAnimationFrame`) a una ventana oculta y entonces salía a los 3
// segundos. No hay destello blanco porque el tema ya está puesto
// (`ponerTemaAntesDeMontar`). Rust también la enseña al cargar la página.
function showWindow() {
	import("@tauri-apps/api/window")
		.then(({ getCurrentWindow }) => getCurrentWindow().show())
		.catch(() => {});
}

// El formato en <html> (`data-formato`, `data-tactil`) antes del primer pintado,
// y el botón «atrás» de Android, que solo existe allí.
currentFormFactor();
call("app_platform")
	.then((p) => {
		// Escritorio: F11 y los controles de la ventana a pantalla completa.
		if (p === "escritorio") {
			initWindow();
			// El icono de la barra de tareas, del color del tema.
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
			{/* Un error de render nunca debe dejar la ventana en blanco. */}
			<ErrorBoundary>
				<LanguageProvider>
					<ThemeProvider>
						<SmoothScrollClient />
						<TooltipProvider>
							<App />
							<Toaster position="bottom-right" />
							{/* Ningún `title` nativo llega a pintarse: se convierte en el Tooltip de la casa. */}
							<NativeTooltips />
							{/* En táctil, mantener pulsado un botón de icono enseña su nombre. */}
							<TouchLabels />
						</TooltipProvider>
					</ThemeProvider>
				</LanguageProvider>
			</ErrorBoundary>
		</React.StrictMode>,
	);
}

// El diccionario del idioma elegido antes del primer pintado (el inglés ya va
// en el paquete): así la app no sale un instante en otro idioma. Si no carga,
// se monta igual y los textos caen al inglés.
void loadDictionary(readLanguage()).finally(() => mount(root));
showWindow();
