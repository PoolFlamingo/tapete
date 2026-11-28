import type { Event } from "@/bindings/Event";
import { useChat } from "@/stores/chat-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { BUBBLE_MS, eventMessage } from "./chat-logic";
import { useDice } from "./dice/queue";
import { newEvents } from "./replay-logic";
import { useScreen } from "./screen";
import { eventSound, playSound } from "./sounds";

/**
 * **Lo que la pantalla hace cuando llega un evento nuevo** (solo los de
 * ahora: lo que llega con la vista entera o en una repetición no suena ni
 * sale en bocadillos): el bocadillo de un mensaje y la cuenta de los que no
 * se han leído, y los sonidos de la mesa (`sonidos.ts`). Lo llama
 * `conexion.ts` por cada parche, ya aplicado a la vista.
 *
 * `soloEfectos`: la repetición, donde los mensajes ya están en el registro y
 * no hay bocadillos ni cuenta de sin leer, solo suena.
 */
export function reactToEvent(ev: Event, effectsOnly = false) {
	const table = useTable.getState();
	const chat = useChat.getState();
	const m = eventMessage(ev);
	const sound = eventSound(ev, table.yo, table.general?.turno.activo ?? null);
	// Quien está silenciado tampoco suena.
	if (sound && !(m && chat.silenciados.includes(m.jugador))) playSound(sound);
	if (effectsOnly || !m || chat.silenciados.includes(m.jugador)) return;
	chat.poner(m.jugador, { seq: m.seq, texto: m.texto, aviso: m.aviso });
	window.setTimeout(() => useChat.getState().quitar(m.jugador, m.seq), BUBBLE_MS);
	const mine = table.yo === m.jugador;
	if (!mine && useScreen.getState().panel !== "chat") chat.sumarSinLeer();
}

/**
 * **Los efectos de la repetición**: una repetición recibe la partida entera de
 * cada punto, no un parche por evento, así que lo que acaba de pasar se saca de
 * lo que la vista nueva trae de más en el registro (`antes` es el de la vista
 * anterior). Si el paso es corto hacia delante, suenan las cartas y el turno y
 * se tiran los dados, como en la partida. Un salto o ir atrás, no; y se apaga en
 * Ajustes > Mesa.
 */
export function reactInReplay(before: readonly Event[]) {
	const rep = useReplay.getState();
	if (!rep.activa || rep.animarMs === 0 || !useUi.getState().mesa.efectosRepeticion) return;
	for (const ev of newEvents(before, useTable.getState().registro)) {
		reactToEvent(ev, true);
		useDice.getState().encolar(ev);
	}
}
