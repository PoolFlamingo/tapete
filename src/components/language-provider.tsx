import "@/lib/storage-keys";
import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";

import { EN, loadDictionary, loadedDictionary } from "@/i18n/load";
import { translate, type Vars } from "@/i18n/translate";
import { errorMessage } from "@/lib/errors";
import { isLang, type Lang, localeOf } from "@/lib/languages";

/**
 * Interface language (judlex pattern).
 *
 * The dictionary is indexed by the **English source string**: the code is written in English
 * and each language is a translation of that string. If a language lacks an entry, the
 * English one shows, and if that is missing too, the source string as is; there is never an
 * empty gap or a technical key on screen. `pnpm i18n` checks that none is missing.
 *
 * A value can be a plural (`{ one, few, many, other }`): the form is chosen by the variable
 * `n`, which must be a number.
 *
 * If the same English word means two things in different places, they are told apart with a
 * context suffix on the source string (`Storage##counter`), which is never shown; never with
 * a second dictionary.
 */
export type { Lang };

const LANG_KEY = "tapete.lang";

/**
 * Marks a string that is translated LATER, somewhere else, with `t()`. At runtime it does
 * nothing; it exists so that `scripts/check-translations.mjs` sees it when the text lives in a data
 * table and is translated far from where it is written.
 */
export function markForTranslation<T extends string>(source: T): T {
	return source;
}

/** The chosen language; with none chosen (or one that no longer exists), English. */
export function readLanguage(): Lang {
	try {
		const l = localStorage.getItem(LANG_KEY);
		return isLang(l) ? l : "en";
	} catch {
		return "en";
	}
}

/**
 * `t()` for the very little that is rendered OUTSIDE the provider: today only
 * `ErrorBoundary`, which has to wrap it so that a failure inside the provider itself does
 * not leave the window blank.
 */
export function standaloneTranslation(es: string, vars?: Vars): string {
	const lang = readLanguage();
	return translate(es, lang, vars, loadedDictionary(lang), EN);
}

type Ctx = {
	lang: Lang;
	setLang: (l: Lang) => void;
	t: (es: string, vars?: Vars) => string;
	/** A Rust error (or any error) in the interface language. */
	message: (e: unknown) => string;
};

const LanguageContext = createContext<Ctx | null>(null);

export function LanguageProvider({ children }: { children: ReactNode }) {
	const [lang, setLangState] = useState<Lang>(readLanguage);
	// The last language requested: if two are requested in a row, the last one wins even if
	// its dictionary arrives first.
	const requested = useRef(lang);

	useEffect(() => {
		// The whole locale and not the code: that way WebKit picks the right Japanese or Chinese
		// glyphs for the ideographs they share.
		document.documentElement.setAttribute("lang", localeOf(lang));
	}, [lang]);

	const value = useMemo<Ctx>(() => {
		const dictionary = loadedDictionary(lang);
		const t = (es: string, vars?: Vars) => translate(es, lang, vars, dictionary, EN);
		return {
			lang,
			setLang: (l) => {
				requested.current = l;
				try {
					localStorage.setItem(LANG_KEY, l);
				} catch {
					/* no storage: the language lives only in this session */
				}
				// The dictionary first and then the switch: while it loads the previous language stays,
				// with no flicker of half-finished texts.
				void loadDictionary(l).then(() => {
					if (requested.current === l) setLangState(l);
				});
			},
			t,
			message: (e) => errorMessage(e, t),
		};
	}, [lang]);

	return <LanguageContext.Provider value={value}>{children}</LanguageContext.Provider>;
}

export function useLang(): Ctx {
	const ctx = useContext(LanguageContext);
	if (!ctx) throw new Error("useLang must be used inside <LanguageProvider>");
	return ctx;
}
