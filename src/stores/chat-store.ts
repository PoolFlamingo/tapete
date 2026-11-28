import { create } from "zustand";
import type { PlayerId } from "@/bindings/PlayerId";
import type { QuickMessage } from "@/bindings/QuickMessage";

/**
 * **Lo que la pantalla recuerda del chat** (H5): el bocadillo de cada
 * jugador, a quién he silenciado y cuántos mensajes no he leído. Los
 * mensajes en sí salen del registro de la partida; esto es solo de pantalla
 * y nunca viaja (silenciar a alguien lo oculta solo para mí).
 */
export type SpeechBubble = {
	/** `seq` del evento: distingue un mensaje nuevo del anterior. */
	seq: number;
	texto: string | null;
	aviso: QuickMessage | null;
};

type ChatStore = {
	bocadillos: Record<number, SpeechBubble | undefined>;
	silenciados: PlayerId[];
	sinLeer: number;
	poner: (player: PlayerId, b: SpeechBubble) => void;
	/** Quita el bocadillo si sigue siendo ese mensaje (no uno más nuevo). */
	quitar: (player: PlayerId, seq: number) => void;
	alternarSilencio: (player: PlayerId) => void;
	sumarSinLeer: () => void;
	marcarLeido: () => void;
	limpiar: () => void;
};

export const useChat = create<ChatStore>((set) => ({
	bocadillos: {},
	silenciados: [],
	sinLeer: 0,
	poner: (player, b) => set((s) => ({ bocadillos: { ...s.bocadillos, [player]: b } })),
	quitar: (player, seq) =>
		set((s) =>
			s.bocadillos[player]?.seq === seq
				? { bocadillos: { ...s.bocadillos, [player]: undefined } }
				: s,
		),
	alternarSilencio: (player) =>
		set((s) => ({
			silenciados: s.silenciados.includes(player)
				? s.silenciados.filter((x) => x !== player)
				: [...s.silenciados, player],
		})),
	sumarSinLeer: () => set((s) => ({ sinLeer: s.sinLeer + 1 })),
	marcarLeido: () => set((s) => (s.sinLeer === 0 ? s : { sinLeer: 0 })),
	limpiar: () => set({ bocadillos: {}, silenciados: [], sinLeer: 0 }),
}));
