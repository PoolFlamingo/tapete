import { useEffect } from "react";
import { toast } from "sonner";
import type { IncomingLink } from "@/bindings/IncomingLink";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { call, on } from "@/lib/ipc";
import { useFriends } from "@/stores/friends-store";
import { useTable } from "@/stores/table-store";

/**
 * A link arrives (`tapete://` or `proxybuilder://`; Rust has already checked the code). A game one
 * leads to “Network play” with the code filled in (with a game in progress nothing is done and a
 * notice is shown); a friend one opens “Friends” with the code in “Add”. The person presses to join
 * or to send the friend request. Returns whether to go to “Play”.
 */
export function acceptLink(e: IncomingLink): boolean {
	if (e.tipo === "amigo") {
		useFriends.getState().pedirAnadir(e.codigo);
		useFriends.getState().abrir();
		return false;
	}
	if (useTable.getState().activa) {
		toast(
			standaloneTranslation(markForTranslation("A game is in progress: leave it to use the link.")),
		);
		return false;
	}
	useFriends.getState().pedirUnirse(e.codigo);
	return true;
}

/**
 * Listens for links (the one that opened the app, which Rust saved, and those that arrive later)
 * and takes you to the “Play” tab with `goToTable` when appropriate.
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
