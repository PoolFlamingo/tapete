import { useEffect } from "react";
import { useTransferUi } from "@/features/transfer/store";
import { call, on } from "@/lib/ipc";

/**
 * **Un `.pbdeck` que otra app abre con esta** (Android, «Abrir con…» desde
 * Archivos, Drive, un mensaje…). Rust (`abrir.rs`) guarda la `content://` y
 * avisa con `pbdeck://abierto`; si la app arrancó con ese fichero, la pantalla
 * aún no escuchaba y lo pide con `pbdeck_pending`.
 *
 * Nada se importa sin preguntar: se abre el diálogo de importar (el mismo que
 * al recibir de otro equipo: `features/pasar/importar-dialog.tsx`), que enseña
 * lo que trae, pregunta con o sin proxies y, si ya está, reemplazar o guardar
 * los dos.
 */
export function useOpenPbdeck() {
	useEffect(() => {
		let alive = true;
		let unlisten: (() => void) | undefined;
		const receive = (uri: string) => useTransferUi.getState().abrirImportar(uri);
		void on("pbdeck://abierto", (uri) => {
			// El aviso ya lo recibimos: lo guardado en Rust no debe repetirse.
			void call("pbdeck_pending").catch(() => {});
			receive(uri);
		}).then((f) => {
			if (alive) unlisten = f;
			else f();
		});
		call("pbdeck_pending")
			.then((uri) => uri && alive && receive(uri))
			.catch(() => {});
		return () => {
			alive = false;
			unlisten?.();
		};
	}, []);
}
