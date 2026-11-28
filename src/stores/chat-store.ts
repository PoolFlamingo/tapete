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
	text: string | null;
	notice: QuickMessage | null;
};

type ChatStore = {
	bubbles: Record<number, SpeechBubble | undefined>;
	muted: PlayerId[];
	unreadCount: number;
	set: (player: PlayerId, b: SpeechBubble) => void;
	/** Removes the bubble if it is still that message (not a newer one). */
	remove: (player: PlayerId, seq: number) => void;
	toggleMute: (player: PlayerId) => void;
	addUnread: () => void;
	markRead: () => void;
	clear: () => void;
};

export const useChat = create<ChatStore>((set) => ({
	bubbles: {},
	muted: [],
	unreadCount: 0,
	set: (player, b) => set((s) => ({ bubbles: { ...s.bubbles, [player]: b } })),
	remove: (player, seq) =>
		set((s) =>
			s.bubbles[player]?.seq === seq ? { bubbles: { ...s.bubbles, [player]: undefined } } : s,
		),
	toggleMute: (player) =>
		set((s) => ({
			muted: s.muted.includes(player) ? s.muted.filter((x) => x !== player) : [...s.muted, player],
		})),
	addUnread: () => set((s) => ({ unreadCount: s.unreadCount + 1 })),
	markRead: () => set((s) => (s.unreadCount === 0 ? s : { unreadCount: 0 })),
	clear: () => set({ bubbles: {}, muted: [], unreadCount: 0 }),
}));
