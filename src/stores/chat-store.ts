import { create } from "zustand";
import type { PlayerId } from "@/bindings/PlayerId";
import type { QuickMessage } from "@/bindings/QuickMessage";

/**
 * **What the screen remembers of the chat** (H5): each player's speech bubble, whom I have
 * muted and how many messages I have not read. The messages themselves come from the game log;
 * this is screen-only and never travels (muting someone hides them only for me).
 */
export type SpeechBubble = {
	/** The event's `seq`: tells a new message apart from the previous one. */
	seq: number;
	texto: string | null;
	aviso: QuickMessage | null;
};

type ChatStore = {
	bocadillos: Record<number, SpeechBubble | undefined>;
	silenciados: PlayerId[];
	sinLeer: number;
	poner: (player: PlayerId, b: SpeechBubble) => void;
	/** Removes the bubble if it is still that message (not a newer one). */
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
