"""Quick experiment: wrong-layout detection en<->uk with letter n-grams vs word lists.

Train n-gram models on one source, test on another (held-out by source).
Usage: python3 -I ngram_exp.py <datadir>
"""
import math, sys, time, gzip, random, re
from collections import Counter

D = sys.argv[1]

# US key char -> Ukrainian char (same scan code), lowercase
EN = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`\\"
UK = "йцукенгшщзхїфівапролджєячсмитьбю'ґ"
E2U = dict(zip(EN, UK))
U2E = {u: e for e, u in E2U.items()}

UK_ALPHA = set("абвгґдеєжзиіїйклмнопрстуфхцчшщьюя'")
EN_ALPHA = set("abcdefghijklmnopqrstuvwxyz'")


def load_freq(path, alpha):
    out = []
    for line in open(path, encoding="utf-8"):
        p = line.split()
        if len(p) != 2:
            continue
        w = p[0].lower().replace("’", "'").replace("ʼ", "'")
        if w and all(c in alpha for c in w) and not w.startswith("'") and not w.endswith("'"):
            out.append((w, int(p[1])))
    return out


def load_dic(path, alpha):
    out = []
    with open(path, encoding="utf-8", errors="ignore") as f:
        next(f)
        for line in f:
            w = line.strip().split("/")[0].lower().replace("’", "'")
            if w.startswith("+cs="):
                w = w[4:]
            if len(w) >= 2 and all(c in alpha for c in w):
                out.append(w)
    return out


class NGram:
    def __init__(self, n, alpha, k=0.1):
        self.n, self.k = n, k
        self.V = len(alpha) + 1  # + boundary
        self.c = Counter()
        self.ctx = Counter()

    def train(self, words_weights):
        n = self.n
        for w, wt in words_weights:
            s = "^" * (n - 1) + w + "$"
            for i in range(n - 1, len(s)):
                h = s[i - n + 1:i]
                self.c[h + s[i]] += wt
                self.ctx[h] += wt
        self.cache = {}

    def lp(self, h, ch):
        return math.log((self.c.get(h + ch, 0) + self.k) / (self.ctx.get(h, 0) + self.k * self.V))

    def score(self, w, alpha):
        n = self.n
        if any(c not in alpha for c in w):
            return -1e9  # impossible char (e.g. '[' in an English candidate)
        s = "^" * (n - 1) + w + "$"
        return sum(self.lp(s[i - n + 1:i], s[i]) for i in range(n - 1, len(s)))


def to_en(w):
    return "".join(U2E.get(c, "?") for c in w)


def to_uk(w):
    return "".join(E2U.get(c, "?") for c in w)


def main():
    uk_dic = load_dic(f"{D}/hs/uk_UA.dic", UK_ALPHA)
    en_dic = load_dic(f"{D}/hs/en_US.dic", EN_ALPHA)
    uk_fw = load_freq(f"{D}/fw/uk_50k.txt", UK_ALPHA)
    en_fw = load_freq(f"{D}/fw/en_50k.txt", EN_ALPHA)
    print(f"uk hunspell stems {len(uk_dic)}, en hunspell stems {len(en_dic)}")
    print(f"uk freq words {len(uk_fw)}, en freq words {len(en_fw)}")

    # Train on hunspell stems (type counts), test on OpenSubtitles token list.
    models = {}
    for n in (2, 3):
        mu = NGram(n, UK_ALPHA); mu.train((w, 1) for w in uk_dic)
        me = NGram(n, EN_ALPHA); me.train((w, 1) for w in en_dic)
        models[n] = (me, mu)

    en_set = set(en_dic) | {w for w, _ in en_fw[:30000]}
    uk_set = set(uk_dic) | {w for w, _ in uk_fw[:30000]}

    def evaluate(test, lang, n, top):
        me, mu = models[n]
        res = {}
        for w, f in test[:top]:
            L = len(w)
            b = "2" if L <= 2 else ("3-5" if L <= 5 else "6+")
            if lang == "uk":
                ukc, enc = w, to_en(w)
            else:
                enc, ukc = w, to_uk(w)
            se, su = me.score(enc, EN_ALPHA), mu.score(ukc, UK_ALPHA)
            correct = (su > se) if lang == "uk" else (se > su)
            r = res.setdefault(b, [0, 0, 0, 0])  # types, type-errors, tokens, token-errors
            r[0] += 1; r[2] += f
            if not correct:
                r[1] += 1; r[3] += f
        return res

    for n in (2, 3):
        for lang, test in (("en", en_fw), ("uk", uk_fw)):
            res = evaluate(test, lang, n, 20000)
            line = ", ".join(f"len {b}: {r[1]}/{r[0]} types wrong ({100*r[1]/r[0]:.1f}%), tokens {100*r[3]/r[2]:.2f}%"
                             for b, r in sorted(res.items()))
            print(f"[{n}-gram] true={lang}: {line}")

    # Collisions: word whose other-layout rendering is also a word (dictionary can't decide)
    for lang, test, other in (("uk", uk_fw, en_set), ("en", en_fw, uk_set)):
        conv = to_en if lang == "uk" else to_uk
        col = [(w, conv(w)) for w, _ in test[:20000] if len(w) >= 2 and conv(w) in other]
        print(f"collisions true={lang} (top20k): {len(col)} e.g. {col[:25]}")

    # How often the en rendering of a uk word contains punctuation [ ] ; ' , . `
    punct = sum(1 for w, _ in uk_fw[:20000] if any(c in "[];',.`\\" for c in to_en(w)))
    print(f"uk top20k whose EN candidate contains punctuation: {punct}/20000")

    # Tech identifiers / proper nouns typed in EN: does the uk candidate win?
    ids = ("git npm ssh kubectl nginx sudo grep vim tmux chmod sql json yaml http https localhost "
           "printf malloc std uint ctx cfg env tsx jsx webpack vite redis dns tcp utf xyz lol brb wtf omg "
           "kyiv lviv kharkiv zelensky shevchenko dnipro odesa ihor oleksandr").split()
    me, mu = models[3]
    flips = [(w, to_uk(w)) for w in ids if mu.score(to_uk(w), UK_ALPHA) > me.score(w, EN_ALPHA)]
    print(f"EN tech/proper tokens where uk trigram wins: {len(flips)}/{len(ids)} {flips}")
    ukids = "ок лол ютуб гугл телеграм вайбер зеленський шевченко кмин їжак ґанок пʼять".replace("ʼ", "'").split()
    flips = [(w, to_en(w)) for w in ukids if me.score(to_en(w), EN_ALPHA) > mu.score(w, UK_ALPHA)]
    print(f"UK slang/proper tokens where en trigram wins: {len(flips)}/{len(ukids)} {flips}")

    # Sizes
    for n in (2, 3):
        me, mu = models[n]
        print(f"{n}-gram dense table: en {28**n} cells, uk {36**n} cells "
              f"(1 byte/cell quantised = {(28**n + 36**n)/1024:.1f} KB total); nonzero en {len(me.c)}, uk {len(mu.c)}")
    for name, words in (("en 30k", [w for w, _ in en_fw[:30000]]), ("uk 30k", [w for w, _ in uk_fw[:30000]]),
                        ("en hunspell stems", en_dic), ("uk hunspell stems", uk_dic)):
        raw = "\n".join(words).encode()
        print(f"wordlist {name}: {len(words)} words, raw {len(raw)//1024} KB, gzip {len(gzip.compress(raw, 9))//1024} KB, "
              f"bloom@1% ~{int(len(words)*9.6/8/1024)} KB")

    # Speed (pure Python, dict lookups) — native code will be ~50-100x faster
    me, mu = models[3]
    words = [w for w, _ in en_fw[:5000]]
    t = time.perf_counter()
    for w in words:
        me.score(w, EN_ALPHA); mu.score(to_uk(w), UK_ALPHA)
    dt = (time.perf_counter() - t) / len(words)
    print(f"pure-Python trigram score of both candidates: {dt*1e6:.1f} us/word")


if __name__ == "__main__":
    main()
