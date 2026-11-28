#!/usr/bin/env node
// Downloads from Scryfall how type lines are printed in each language, so that
// the engine can translate them offline when a card has no printing in the
// design language.
//
//   node scripts/tipos-impresos.mjs            # every language that has cards
//   node scripts/tipos-impresos.mjs fr de      # only these
//
// Goes through the cards of each language (`lang:xx`, with tokens, one printing
// per card) and, for each face, pairs the types part in English ("Legendary
// Artifact Creature") with the printed one ("Criatura artefacto legendaria"),
// and each single subtype in English with the printed one. Among several forms
// it keeps the most frequent one (the most recent on a tie). Writes
// `src-tauri/crates/proxy-core/assets/printed-types.json` and reports the types
// and subtypes of the Scryfall catalogs that a language does not have.
//
// The languages without printed cards (ro, pl, nl, uk) are not here: for them
// the hand-written table in `language_types.rs` rules.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const OUTPUT = join(ROOT, "src-tauri/crates/proxy-core/assets/printed-types.json");
const LANGUAGES = ["es", "fr", "de", "it", "pt", "ru", "ja", "ko", "zhs", "zht"];
const CATALOGS = [
	"creature-types",
	"land-types",
	"artifact-types",
	"enchantment-types",
	"spell-types",
	"planeswalker-types",
	"battle-types",
];
const SEPARATOR = /\s*[—―～]\s*/u;

const headers = {
	"User-Agent": "tapete-tipos/1.0 (+https://tapete.zodhub.app)",
	Accept: "application/json",
};

/** A 110 ms gap between requests, even with several languages at once (Scryfall asks for 10/s at most). */
let last = Promise.resolve();
function waitTurn() {
	const mine = last.then(() => new Promise((r) => setTimeout(r, 110)));
	last = mine;
	return mine;
}

async function request(url) {
	for (let attempt = 0; attempt < 12; attempt++) {
		await waitTurn();
		try {
			const r = await fetch(url, { headers, signal: AbortSignal.timeout(60_000) });
			if (r.ok) return r.json();
			if (r.status === 404) return null;
			console.error(`HTTP ${r.status} at ${url}`);
		} catch (e) {
			console.error(`${e.message} at ${url}`);
		}
		await new Promise((r) => setTimeout(r, Math.min(30_000, 2000 * (attempt + 1))));
	}
	throw new Error(`Scryfall does not answer: ${url}`);
}

/** Counts a printed form; the most frequent one wins and, on a tie, the one that appeared first. */
function count(map, key, value) {
	const m = map.get(key) ?? new Map();
	map.set(key, m);
	m.set(value, (m.get(value) ?? 0) + 1);
}

function winner(m) {
	let best = null;
	let times = 0;
	for (const [v, n] of m) {
		if (n > times) {
			best = v;
			times = n;
		}
	}
	return best;
}

const CONJUNCTIONS = new Set(["et", "y", "e", "und", "и", "and"]);

/**
 * The subtypes that no card carries on their own ("Druid") are taken from the
 * lines with several ("Elf Druid" → "Elfo Druida"): if only one subtype of a
 * line is unknown and exactly one word is left over in the printed one, that is
 * it. It repeats until nothing new comes out.
 */
function learnFromMultiples(subtypes, multiples) {
	const known = (en) => (subtypes.has(en) ? winner(subtypes.get(en)) : null);
	for (let changed = true; changed; ) {
		changed = false;
		for (const { en, printed } of multiples) {
			const words = printed.split(/[\s,、・／/]+/u).filter((p) => p && !CONJUNCTIONS.has(p));
			if (words.length !== en.length) continue;
			const unknown = en.filter((w) => !known(w));
			if (unknown.length !== 1) continue;
			const rest = words.filter((p) => !en.some((w) => known(w) === p));
			if (rest.length !== 1) continue;
			count(subtypes, unknown[0], rest[0]);
			changed = true;
		}
	}
}

/** The faces with their type in English and their printed type. */
function faces(c) {
	const list = c.card_faces?.some((f) => f.printed_type_line) ? c.card_faces : [c];
	return list
		.map((f) => ({ en: f.type_line ?? c.type_line, printed: f.printed_type_line }))
		.filter((f) => f.en && f.printed && !f.en.includes(" // "));
}

async function wholeLanguage(lang) {
	const types = new Map();
	const subtypes = new Map();
	const multiples = [];
	const q = new URLSearchParams({
		q: `lang:${lang}`,
		unique: "cards",
		order: "released",
		dir: "desc",
		include_extras: "true",
		include_multilingual: "true",
	});
	let url = `https://api.scryfall.com/cards/search?${q}`;
	let page = 0;
	while (url) {
		const r = await request(url);
		if (!r) break;
		for (const c of r.data) {
			if (c.lang !== lang) continue;
			for (const f of faces(c)) {
				const [typeEn, ...subEn] = f.en.split(" — ");
				const [typePrinted, ...subPrinted] = f.printed.split(SEPARATOR);
				if (subEn.length !== subPrinted.length || !typePrinted.trim()) continue;
				count(types, typeEn.trim().replace(/\s+/g, " "), typePrinted.trim());
				if (subEn.length === 1 && /\s/.test(subEn[0].trim())) {
					multiples.push({ en: subEn[0].trim().split(/\s+/), printed: subPrinted[0].trim() });
				}
				const singleEn = subEn[0]?.trim();
				const singlePrinted = subPrinted[0]?.trim();
				if (
					singleEn &&
					singlePrinted &&
					!/\s/.test(singleEn) &&
					!/[\s,、・／/]/.test(singlePrinted)
				) {
					count(subtypes, singleEn, singlePrinted);
				}
			}
		}
		url = r.has_more ? r.next_page : null;
		if (++page % 20 === 0) console.error(`${lang}: ${page} pages`);
	}
	learnFromMultiples(subtypes, multiples);
	console.error(`${lang}: ${types.size} types, ${subtypes.size} subtypes`);
	const sorted = (m) =>
		Object.fromEntries(
			[...m].sort(([a], [b]) => a.localeCompare(b)).map(([k, v]) => [k, winner(v)]),
		);
	return { types: sorted(types), subtypes: sorted(subtypes) };
}

const requested = process.argv.slice(2);
const list = requested.length ? requested : LANGUAGES;
let previous = { languages: {} };
try {
	previous = JSON.parse(readFileSync(OUTPUT, "utf8"));
} catch {}

const catalogs = new Map();
for (const c of CATALOGS)
	catalogs.set(c, (await request(`https://api.scryfall.com/catalog/${c}`))?.data ?? []);
const supertypes = (await request("https://api.scryfall.com/catalog/supertypes")).data;
const cardTypes = (await request("https://api.scryfall.com/catalog/card-types")).data;

const byLanguage = { ...previous.languages };

/** Saved when each language finishes: if it is interrupted, what was downloaded is not lost. */
function save() {
	const output = {
		source:
			"Scryfall: English type and printed type of each face, by language (scripts/tipos-impresos.mjs)",
		languages: Object.fromEntries(
			Object.entries(byLanguage).sort(([a], [b]) => a.localeCompare(b)),
		),
	};
	writeFileSync(OUTPUT, `${JSON.stringify(output, null, "\t")}\n`);
}

// Three at a time: each language is hundreds of pages.
for (let i = 0; i < list.length; i += 3) {
	await Promise.all(
		list.slice(i, i + 3).map(async (lang) => {
			byLanguage[lang] = await wholeLanguage(lang);
			save();
		}),
	);
}

// What is missing compared with the Scryfall catalogs.
for (const lang of list) {
	const d = byLanguage[lang];
	const missingTypes = [...supertypes, ...cardTypes].filter(
		(t) => !d.types[t] && !Object.keys(d.types).some((k) => k.split(" ").includes(t)),
	);
	const all = [...catalogs.values()].flat();
	const missingSubtypes = all.filter((s) => !d.subtypes[s]);
	console.error(
		`${lang}: missing types ${missingTypes.join(", ") || "—"}; untranslated subtypes ${missingSubtypes.length}/${all.length}`,
	);
}
