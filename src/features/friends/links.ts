import { useEffect } from "react";
import { toast } from "sonner";
import type { IncomingLink } from "@/bindings/IncomingLink";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { call, on } from "@/lib/ipc";
import { useFriends } from "@/stores/friends-store";
import { useTable } from "@/stores/table-store";

/**
 * Llega un enlace (`tapete://` o `proxybuilder://`; Rust ya comprobó el código). Uno de
 * partida lleva a «Jugar en red» con el código puesto (con una partida en marcha no se hace
 * nada y se avisa); uno de amigo abre «Amigos» con el código en «Añadir». Unirse o pedir
 * amistad lo pulsa la persona. Devuelve si hay que ir a «Jugar».
 */
export function acceptLink(e: IncomingLink): boolean {
	if (e.tipo === "amigo") {
		useFriends.getState().pedirAnadir(e.codigo);
		useFriends.getState().abrir();
		return false;
	}
	if (useTable.getState().activa) {
		toast(
			standaloneTranslation(
				markForTranslation("Hay una partida en marcha: sal de ella para usar el enlace."),
			),
		);
		return false;
	}
	useFriends.getState().pedirUnirse(e.codigo);
	return true;
}

/**
 * Escucha los enlaces (el que abrió la app, que Rust guardó, y los que lleguen después) y
 * lleva a la pestaña «Jugar» con `irAMesa` cuando toca.
 */
export function useIncomingLinks(goToTable: () => void) {
	useEffect(() => {
		let unlisten: (() => void) | undefined;
		let alive = true;
		const receive = (e: IncomingLink) => {
			if (acceptLink(e)) goToTable();
		};
		void on("enlace://entrante", receive).then((f) => {
			if (alive) unlisten = f;
			else f();
		});
		call("deep_link_pending")
			.then((e) => e && alive && receive(e))
			.catch(() => {});
		return () => {
			alive = false;
			unlisten?.();
		};
	}, []);
}
