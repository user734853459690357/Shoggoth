# Research: scoring approaches for en/uk wrong-layout detection

Issue: #3 "Scoring approaches for en/uk detection" (Shoggoth). Researched 2026-12-20.

**Setting.** A low-level keyboard hook buffers the current word as scan codes. At a word boundary the buffer is rendered under both the English (US) and the Ukrainian layout, giving two Candidates (`ghbdsn` / `привіт`). Shoggoth must decide whether to convert the word. On the Ukrainian layout the keys `[ ] ; ' , .` give `х ї ж є б ю`, and `` ` `` gives the apostrophe. So the English Candidate of a Ukrainian word often contains punctuation.

## TL;DR

- **Use both, in layers.** Check a frequency-ranked word list first, then fall back to a letter-trigram model, and convert only when the margin is large. Neither approach is enough alone:
  - n-grams alone get about 1–6 % of 3–5-letter words wrong. They also flip common tech tokens (`git`, `http`, `dns`, `tcp`).
  - Word lists alone can't judge unknown words: names, slang, inflected forms, typos.
  - Every recent open-source switcher that targets this problem uses the layered design: UaSwitch (uk/en, Windows), WaySwitch, xneur and Kright.
- **Speed is not a concern.** Scoring one Candidate is about 5–10 table lookups for the trigram model and one hash lookup for the word list. In native code that is well under 1 µs. The binding limit is Windows' `LowLevelHooksTimeout`: the hook is *silently removed* if it takes too long (max 1000 ms). Microsoft recommends handing work off to a worker thread anyway.
- **Table sizes:**
  - Bigram tables: about 2 KB.
  - Dense trigram tables: about 67 KB at 1 byte per cell for both languages, or about 24 K non-zero cells if stored sparse.
  - Word lists of 30–80 k words: about 110–400 KB gzipped each (UaSwitch ships `uk.txt.gz` at 394 KB and `en.txt.gz` at 229 KB).
  - A Bloom filter of 30 k words at 1 % false positives: about 35 KB.
- **Licences:**
  - English hunspell/SCOWL: permissive (notice only).
  - Ukrainian hunspell (LibreOffice `uk_UA`): MPL 1.1. Do *not* take the raw `dict_uk` data, which is CC BY-NC-SA 4.0.
  - Wikipedia, FrequencyWords and wordfreq: CC BY-SA 4.0.
  - Leipzig corpus downloads: CC BY, per their terms page.
  - OpenSubtitles: attribution requested, no formal licence.
  - Shipping derived tables in a binary is fine if you add attribution and keep the data files under their own licence, as WaySwitch and UaSwitch do. For a personal build that is never redistributed, the licence obligations mostly don't apply.

## 1. Which scoring approach

### What each approach is

| Approach | How it decides | Strengths | Weaknesses |
|---|---|---|---|
| **Letter n-gram model** (bigram/trigram Markov log-probabilities with `^`/`$` boundary markers) | Compare log P(en Candidate \| en model) with log P(uk Candidate \| uk model). Both Candidates have the same length, so the totals compare directly. | Generalises to unseen words: inflections, names, neologisms. Tiny and fast. Gives a graded *margin*. | Weak on 2–3-letter words because there is little evidence. Flips English abbreviations and code tokens that look "un-English" (`git`→`пше`, `http`→`реез`). Can't separate true collisions (`руку`↔`herb`). |
| **Word list / hunspell** | Is the Candidate a known word? Better: what is its frequency rank? | Near-certain when exactly one Candidate is a known word. Settles short words (`yt`→`не`, `vb`→`ми`). | Unknown words get no signal. A full hunspell check (affix expansion) is heavier and needs the hunspell engine. Frequency lists contain noise (Russian words in the uk subtitle list). Collisions where both Candidates are words. |
| **Negative n-grams** (xneur's "proto": a list of letter pairs/triples that *never* occur in a language) | If a Candidate contains an impossible n-gram, rule that language out. | Very cheap, few false positives. | Coarse: only rules languages out, no ranking. Says nothing about most short words. |
| **Combination** (the recommendation) | Word list, then n-gram margin, then thresholds. | Best accuracy. A dictionary hit outranks the statistics, and the statistics cover the long tail. | Two kinds of data to ship and calibrate. |

### Small experiment (run for this research)

Script: `/tmp/claude-1000/s/233772258749/scratchpad/exp/ngram_exp.py` (plus `exp/errs.py`).

- Models: add-k smoothed trigram and bigram models. They were trained on hunspell stems (`en_US.dic` 49 k, `uk_UA.dic` 332 k) or on OpenSubtitles frequency lists (hermitdave/FrequencyWords 2018).
- Test: the most frequent words of the *other* source, or held-out alternate ranks.
- Method: render each word in the other layout and check whether the right Candidate scores higher. No word list and no threshold, just a plain argmax.

| Model / training | true en, len 3–5, types wrong | true uk, len 3–5, types wrong | len 6+ | len 2 |
|---|---|---|---|---|
| bigram, hunspell stems | 1.1 % | 7.7 % | ≤1 % | 17–34 % |
| trigram, hunspell stems | 0.8 % | 6.0 % | ≤0.8 % | 13–34 % |
| trigram, frequency list (even ranks train, odd test) | 1.6 % | 2.1 % | – | – |
| trigram, frequency + hunspell | 1.1 % | 2.6 % | – | – |

Observations:

- **Training data matters more than n-gram order.** Ukrainian stems from hunspell lack inflected endings, so the stem-trained uk model did poorly on real (inflected) text. Training on running-text frequency lists fixed most of it.
- **Trigram beats bigram, but only modestly.** Words of 6+ letters are essentially solved by either.
- **Words of 2 letters must not be decided by n-grams.** Leave them to the word list, or don't convert them.
- **The remaining errors are mostly true collisions and noise:**
  - uk words whose en Candidate is also an English word: `руку`/`herb`, `рук`/`her`.
  - English acronyms: `ceo`, `cnn`, `bbc`, `nbc`, `fyi`.
  - Russian words in the uk subtitle list: `еще`, `куда`, `офис`.
- **Collisions** (both Candidates appear in the word lists, top 20 k): 143 uk words and 186 en words. Almost all are 2–3 letters (`the`↔`еру`, `he`↔`ру`, `не`↔`yt`). Some of these are caused by junk in the lists.
- **Punctuation:** 6,389 of the top 20 k uk words (32 %) produce an en Candidate containing `[ ] ; ' , .` or `` ` ``. A Candidate that contains a character that can't occur in a word is strong evidence by itself. Handle a trailing `,` or `.` carefully, though: it may be real punctuation. UaSwitch strips a trailing character only if it is punctuation in *both* renderings (`core()` in `build_model.py`).
- **Tech and proper nouns:** 10 of 45 English tech tokens or proper nouns lost to the uk trigram: `git`, `http`, `https`, `ctx`, `cfg`, `dns`, `tcp`, `utf`, `xyz`, `wtf`. None of the 12 Ukrainian slang words or names tested were flipped. This is the main false-positive risk, and it needs a word list of tech terms, rules (CamelCase, digits, ALLCAPS), a per-app exclusion list and a user exception list.
- **Speed:** pure-Python trigram scoring of both Candidates took 6.5 µs per word. A C or C++ array lookup is roughly 50–100× faster, so well under 1 µs.

Accuracy summary for 3–5-letter words:

- Plain trigram argmax: about 1–2.5 % of word types wrong when trained on running text. Token-weighted error is lower for English and similar for Ukrainian.
- Word list first: removes most errors on common words.
- Margin threshold plus minimum length: trades the remaining false positives for missed conversions. Missing a conversion is cheap; a false conversion is expensive.

These numbers are a quick, uncalibrated estimate. The noisy data hurt the results, and the follow-up should rebuild them with cleaned data.

### Speed in the hook

- `LowLevelKeyboardProc` must return within `LowLevelHooksTimeout` (capped at 1000 ms since Windows 10 1709). "On Windows 7 and later, the hook is silently removed". Microsoft also says the hook thread should "pass the work off to a worker thread and then immediately return". Source: <https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc>.
- Both approaches cost O(word length) with no allocation: a hash-set lookup plus about 10 array reads per Candidate. That fits easily under 1 ms even inline. Keep `ToUnicodeEx` and the replacement typing (SendInput) off the hook thread.

## 2. Corpora and dictionaries, with licences

| Resource | Content | Licence (primary source) | Notes |
|---|---|---|---|
| **SCOWL / ESDB → en_US hunspell** | English word list, about 49.5 k stems in LibreOffice `en_US.dic` (552 KB) | Permissive notice-only: "Permission to use, copy, modify, distribute, and sell … provided that the above copyright notice appears in all copies" (<https://github.com/en-wl/wordlist/blob/master/Copyright>). The affix-file and UKACD clauses add more notices for larger lists or affix use. | Good English "known word" base. Add a tech-term list on top. |
| **LibreOffice `uk_UA` hunspell** (from brown-uk/dict_uk) | `uk_UA.dic` 8.9 MB / 350 k entries, `uk_UA.aff` 212 KB | "This dictionary is licensed under MPL (Mozilla Public License) 1.1" (<https://github.com/LibreOffice/dictionaries/blob/master/uk_UA/README_uk_UA.txt>, also <https://github.com/brown-uk/dict_uk/blob/master/distr/hunspell/README.md>) | MPL is file-level copyleft: ship the data file unmodified, or publish your changes to it. Stems are poor n-gram training data; see the experiment above. |
| **brown-uk/dict_uk** (raw data) | Full Ukrainian morphological dictionary | Data: **CC BY-NC-SA 4.0**. Software: GPL 3+. "derivative projects have different licenses" (<https://github.com/brown-uk/dict_uk>) | Avoid the raw data for anything you redistribute (NonCommercial). Use the MPL hunspell build instead. |
| **hermitdave/FrequencyWords** | OpenSubtitles 2016/2018 word-frequency lists, `uk_50k` and `en_50k` included (`uk_full` 5.5 MB) | "MIT License for code", "CC-by-sa-4.0 for content" (<https://github.com/hermitdave/FrequencyWords>) | The uk list contains Russian words (`перевод`, `чёрт`, `еще`). Filter out ё/ы/э/ъ and cross-check against Russian frequency. WaySwitch uses it. |
| **wordfreq** (Robyn Speer) | Combined frequencies from Wikipedia, subtitles, news, books, web and Twitter. Ukrainian is supported. | Code Apache-2.0. Data "may be redistributed under a Creative Commons Attribution-ShareAlike 4.0 license". Wikipedia, OpenSubtitles (attribution) and Google Books sources are credited (<https://github.com/rspeer/wordfreq>) | **Sunset:** no longer updated (see `SUNSET.md`). Still the cleanest ready-made uk+en frequency source. UaSwitch uses it, filtering out words where `freq_ru > 4·freq_uk`. |
| **Wikipedia dumps** | Raw text, any size | Text under CC BY-SA 4.0 and GFDL (<https://dumps.wikimedia.org/legal.html>) | Encyclopedic register with many proper nouns. Needs wiki-markup cleanup. |
| **Leipzig Corpora Collection** | Sentence and word-frequency files per language, `ukr_wikipedia_2021_10K` … 1M, ukr news/web. Files include `*-words.txt` frequency lists. | The terms page says the downloadable corpora are **CC BY** and the wider services CC BY-NC (<https://wortschatz.uni-leipzig.de/en/usage>). The page sits behind an Anubis bot check and couldn't be fetched directly. The CC BY statement comes from the search-engine copy of that page, so check it in a browser. | Download works: `https://downloads.wortschatz-leipzig.de/corpora/ukr_wikipedia_2021_10K.tar.gz` (2.2 MB). Ready-made word frequencies, cleaner than subtitles. |
| **OPUS OpenSubtitles** (v2024: 93 languages, 41 G tokens) | Conversational text, close to chat typing | No formal licence. "Please, add a link to http://www.opensubtitles.org/ … I promised this when I got the data". Takedown policy: "We do not own any of the text" (<https://opus.nlpl.eu/legacy/OpenSubtitles.php>) | Legally the murkiest. Prefer derived lists (FrequencyWords, wordfreq) that state CC BY-SA. |
| **lang-uk UberText** (665 M tokens; UberText 2.0: 3.27 G) | News, Wikipedia, fiction | "distributed on condition of Fair Use for the needs of statistical and scientific analysis" (<https://lang.org.ua/en/corpora/>) | Fine for computing statistics yourself. Redistributing raw text is not covered. |
| **Norvig / Google Books Ngrams** | English letter n-gram counts (669 bigrams, 8,653 trigrams) | Norvig's page states no licence (<https://norvig.com/mayzner.html>). It derives from Google Books Ngrams, which wordfreq credits (CC BY 3.0, per Google's dataset page; not re-verified here). | English only. enru_change uses it. |

**Can derived tables be shipped inside a binary?**

- Permissive sources need only the notice: SCOWL, and CC BY (Leipzig).
- **CC BY-SA 4.0** (Wikipedia, FrequencyWords, wordfreq): an embedded word list is a copy or adaptation, so it needs attribution and must stay CC BY-SA. The *program* doesn't become CC BY-SA. Keep the data as a separate file or resource with its own licence notice. WaySwitch does this ("Код проекта … по MIT и на эти файлы не распространяется" — the code licence does not cover the data files, `wayswitch/data/LICENSE`). UaSwitch does too (README plus `THIRD-PARTY-NOTICES.txt`).
- Aggregated letter-trigram probabilities are much further from the source text. They are arguably not a copyrightable adaptation, but EU database rights could apply. Attributing anyway costs nothing.
- **MPL 1.1** (uk hunspell): ship the file unmodified, or publish changes to that file.
- **NC** sources (dict_uk raw data, Leipzig "services"): fine for personal use, but they block any future distribution.
- This is not legal advice. For a personal-use binary that is never distributed, none of the distribution clauses apply.

## 3. Realistic table sizes

Measured in the experiment, plus the sizes shipped by prior art.

| Artefact | Size |
|---|---|
| Bigram dense tables, en (27+1)² and uk (35+1)², 1 byte each | **≈2 KB** total |
| Trigram dense tables, en 28³ = 21,952 cells and uk 36³ = 46,656 cells, 1 byte quantised | **≈67 KB** total (≈134 KB as int16, ≈270 KB as float32) |
| Trigram non-zero cells (sparse) | en ≈8.3 k, uk ≈15.6 k. As a hash or sorted array with 3-byte key + 1 byte: **≈100 KB**, or less with a perfect hash |
| Kright bigram tables (C# source literals, ~11 languages) | `LanguageModelData.cs` 173 KB of source text |
| WaySwitch trigram JSON (gz) | en 99 KB, ru 119 KB |
| Word list, 30 k most frequent (plain, gzip -9) | en 229 KB raw / 110 KB gz. uk 434 KB raw / 135 KB gz |
| UaSwitch word lists (gz) | `uk.txt.gz` 403 KB (80 k words), `en.txt.gz` 234 KB (60 k) |
| WaySwitch word lists (gz) | `en.words.gz` 256 KB, `ru.words.gz` 296 KB |
| Bloom filter, 1 % false positives | 30 k words ≈35 KB, 50 k ≈57 KB, 332 k uk stems ≈389 KB |
| Full hunspell (if loading the engine) | en 552 KB .dic + 3 KB .aff. uk 8.9 MB .dic + 212 KB .aff |

A frequency *rank* (not only membership) is useful: the rules below depend on it. Store it as a hash map from word to rank, or as a sorted list; in memory that is about 1–3 MB per 50 k words with std containers. Alternatively use a minimal perfect hash plus a 2-byte rank array, about 150–250 KB per list.

## 4. Prior art

| Project | Platform / licence | Langs | Approach | Accuracy published? | Known failure modes / notes |
|---|---|---|---|---|---|
| **xneur / gxneur** (<https://github.com/AndrewCrewKuznetsov/xneur-devel>) | Linux X11, GPL-2+ | many; `ua` data in forks such as <https://github.com/linuxbuh/xneur> | `check_lang()` in `xneur/lib/ai/detection.c` runs a cascade: (1) regex "dictionary" (URLs, IPs, user words), (2) enchant/aspell spell check of each layout rendering, (3) optional misprint check (Levenshtein ≤ 3 to spell suggestions), (4) **negative bigram "proto"**, then (5) **negative trigram "big_proto"**: lists of letter pairs/triples impossible in the language (en: 69 bigrams / 8,990 trigrams; ua: 231 / 19,175) | No | Mostly unmaintained. Widely known for false triggers. Needs aspell dictionaries installed. Rule-out-only n-grams can't break ties. |
| **UaSwitch** (<https://github.com/uaswitch/UaSwitch>) | **Windows, C#, MIT code** | **uk/en** | Closest match to Shoggoth. `src/model/build_model.py` mirrors `AutoDetector.cs`: (1) if the current Candidate is a known word, keep it, except a rare word of ≤3 letters whose alternative is 30× more frequent (`yt`→`не`); (2) if the alternative is "known" (rank < 1500 for ≤2 letters, < 8000 for 3 letters, any rank for longer words), convert; (3) otherwise only for length ≥ 4 and not ALLCAPS, convert when the trigram average log-prob of the current Candidate is below −4.6 and the alternative beats it by more than 2.0. Skips digits, `@`, CamelCase and ALLCAPS acronyms. User exception list. Per-app language. | The calibration script prints rates, but no numbers are published | Russian contamination of uk data (filtered). Short slang (`gta`) needs a forced list. |
| **WaySwitch** (<https://github.com/Wetoshkin/WaySwitch>) | Linux Wayland, MIT (data CC BY-SA) | ru/en | Dictionary plus character trigram (`wayswitch/ngram.py`, add-k 0.1, average log-prob). A dictionary word can lose to a much more frequent other-layout word "при большом перевесе частоты и подтверждении триграммами" (only with a large frequency advantage confirmed by trigrams). Short-word fixes off by default. Has `tests/test_dictionary_collisions.py`. | No | README lists "rare dictionary collisions" (`nen`→«тут») and no guarantee for rare names or abbreviations out of context. |
| **Kright** (<https://github.com/walteryaron/kright>) | macOS + Windows (.NET 8), MIT | en, uk, ru, he, … | Per-language **character bigram** Markov model built from hunspell `.dic` stems (`tools/gen_models*.swift`). Symmetric test: convert only if the typed word scores below the source threshold *and* the converted word scores above the target threshold. The threshold is the midpoint between the 10th percentile of real words and the 90th percentile of random strings. | No | Bigram-only, no word list, so it is weak on short words. Opt-in auto-fix. |
| **enru_change** (<https://github.com/oditynet/enru_change>) | Linux X11, Apache-2.0 | ru/en | Letter n-grams up to 5 (Norvig English, self-built Russian from ~20–30 books) | No; the author says the result "is not ideal" | Corpus too small. |
| **KeySwitch** (<https://github.com/olegius88/keyswitch>) | Win/Linux/macOS, Rust, GPL-3 | en/ru | Trained contextual models (KSLM: word plus surrounding phrase) plus Hunspell | – | Heavier, ML-style. Shows that using context beyond one word is the next step. |
| **AURA Switcher** (<https://github.com/klbk/aura-switcher-app>) | macOS/Windows, GPL-3 | 49 incl. uk | System (macOS) dictionary, falling back to its own language model | – | – |
| **xswitcher** (<https://github.com/ds-voix/xswitcher>) | Linux X11, AGPL-3 | – | Regex rules over key-event chains, no language model | – | Manual or rules only. |

**Common themes in prior art:**

1. A known-word check is the first gate in every serious implementation.
2. n-grams are the fallback for unknown words, with a *margin* and an *absolute badness* threshold, not a plain argmax.
3. Short words are special-cased by frequency rank.
4. Heuristic exclusions: digits, `@`, CamelCase, ALLCAPS, URLs, password fields, terminals, per-app rules.
5. A user exception list (always convert / never convert).
6. None of these projects publishes a measured accuracy.

## 5. Recommendation

**Layered scorer, evaluated in order and stopping at the first decision:**

1. **Hard skips** (never convert): the token contains digits, `@`, `/`, `:` or `\`, is CamelCase or snake_case, is ALLCAPS of 2+ letters, or the current app or field is excluded (password field, terminal or IDE, per user choice).
2. **Impossible characters:** if the en Candidate has `[ ] ; ' \`` *inside* the word (not a trailing `,`/`.` that is punctuation in both renderings), the en Candidate is impossible. Same for a uk Candidate containing characters that can't occur in Ukrainian.
3. **Known-word check** on frequency-ranked lists (uk filtered for Russian; en plus a tech or code vocabulary):
   - Current Candidate known → keep it. Exception: it is short (≤3 letters) and rare, and the alternative is short and much more frequent (UaSwitch uses a 30× rank ratio).
   - Current unknown and alternative known (with rank caps for 2–3 letters) → convert.
4. **Trigram fallback**, only for length ≥ 4 and when neither Candidate is known: convert if `score(current)` is below an absolute floor *and* `score(alt) − score(current)` is above a margin. Use the average log-prob per character.
5. **User overrides:** an always/never list, and learn from the user's undo actions (an undo right after an auto-conversion adds the word to "never").

**Data:**

- Train the trigram model on **running-text frequency lists** (wordfreq or Leipzig, word-weighted by roughly √ or log of frequency), not on hunspell stems.
- Known-word lists: top about 60–80 k per language from wordfreq or Leipzig, plus SCOWL for English.
- Ship it all as separate resource files with a `THIRD-PARTY-NOTICES` file: SCOWL notice, CC BY-SA 4.0 attribution (wordfreq, Wikipedia, OpenSubtitles), and MPL 1.1 if the uk hunspell file is used.
- Expected total: about 70 KB for n-grams plus about 300–650 KB of gzipped word lists, or about 1–3 MB in memory.

**Trade-offs:**

- *n-gram only:* smallest (2–67 KB) and simplest, but too many false conversions on acronyms and code, and unusable for ≤3 letters.
- *Word list only:* precise on common words but silent on the long tail. Ukrainian inflection makes the long tail large.
- *Full hunspell engine:* best coverage of uk inflection, but 9 MB of data, an extra native dependency and slower per call (still sub-ms). It can be an optional tier later.
- *Combination (recommended):* more data and more thresholds to tune, but it matches the prior art and the measured error profile.

**Build a calibration harness** like UaSwitch's `build_model.py`: simulate wrong-layout typing over a held-out frequency sample (both uniform and Zipf-weighted) and report:

- missed conversions (false negatives);
- false conversions (false positives);
- a fixed list of tech tokens and names (`git`, `http`, `kubectl`, `kyiv`, `zelensky`, …).

## Open questions for the "Detection rules" grilling session

1. **Precision target:** what false-conversion rate is acceptable, per 1,000 words typed? That sets the margin and absolute floor. Prior art favours precision; missing a conversion is cheap.
2. **Minimum word length** for the n-gram fallback: 4 (as in UaSwitch) or 5? Should ≤2-letter words ever be converted (`yt`→`не`, `vb`→`ми`, `lf`→`да`; WaySwitch has this off by default)?
3. **Short-word rank rules:** rank caps for "known" at length 2 and 3, and the frequency ratio needed to override a known current word.
4. **Trailing punctuation:** how to treat a trailing `,` `.` `;` `'` that is a letter in one layout (`б ю ж є`) and punctuation in the other, e.g. `ghbdsn,` → `привіть` vs `привіт,`?
5. **Apostrophe:** support both ASCII `'` and `ʼ` (U+02BC), and normalise before lookup?
6. **Exclusions:** CamelCase, ALLCAPS, digits, URLs; per-app defaults (terminals, IDEs); password fields.
7. **Ambiguity:** when both Candidates are known (collisions such as `руку`/`herb`, `тут`/`nen`) or the margin is small, should Shoggoth do nothing, use the previous word's language as context, or follow the current layout?
8. **Sentence context:** let the language of the previous 1–2 words bias the decision (KeySwitch-style)? It is cheap and removes many collisions.
9. **Learning:** treat undo, Backspace right after a conversion, or a manual hotkey conversion as feedback. Where are user lists stored?
10. **Data sources:** wordfreq (frozen, CC BY-SA, already Russian-filterable), Leipzig (CC BY, fresher), or both? Add a curated tech or code vocabulary?
11. **Russian:** if Russian text is ever typed, should it be treated as "not Ukrainian"? Russian-only letters ё ы э ъ never appear in Ukrainian Candidates, but Russian words in Ukrainian corpora inflate false matches.
12. **Hunspell tier:** is a full uk hunspell check (9 MB) worth adding for inflected forms missing from the frequency list?
