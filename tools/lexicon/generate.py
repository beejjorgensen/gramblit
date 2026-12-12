#!/usr/bin/env python3
"""Generate data/en/lexicon.txt from Moby Part-of-Speech, WordNet's exception lists, and
the hand-curated list in curated.txt. See tools/lexicon/README.md.

Usage: generate.py MOBYPOS_TXT WORDNET_DICT_DIR OUT_DIR

Writes OUT_DIR/lexicon.txt, lines of word<TAB>lemma<TAB>TAG[,TAG...] (docs/text-model.md
§ Lexicon) sorted by the word's UTF-8 bytes, and OUT_DIR/inflections.txt, lines of
lemma<TAB>TAG<TAB>word sorted by lemma and tag, for the tags inflection transforms use.
Gramblit binary-searches both, so they must stay sorted. The same inputs always give the
same files. A word in curated.txt keeps exactly its curated readings; everything else comes
from Moby plus regular inflection.
"""

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
WORD = re.compile(r"^[A-Za-zÀ-ÖØ-öø-ÿ][A-Za-zÀ-ÖØ-öø-ÿ'-]*$")
VOWELS = "aeiou"


def read_curated():
    readings = {}
    with open(os.path.join(HERE, "curated.txt"), encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            word, lemma, tags = line.split("\t")
            readings.setdefault(word, []).append((lemma, tags.split(",")))
    return readings


def read_exc(path):
    """form -> [lemma], from a WordNet *.exc file."""
    out = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            parts = line.split()
            if len(parts) >= 2 and "_" not in parts[0]:
                out.setdefault(parts[0], []).extend(p for p in parts[1:] if "_" not in p)
    return out


def ends_cvc(w):
    """Consonant-vowel-consonant ending in a one-vowel-group word: stop -> stopped."""
    if len(w) < 3 or w[-1] in VOWELS + "wxy" or w[-2] not in VOWELS or w[-3] in VOWELS:
        return False
    return len(re.findall(r"[aeiouy]+", w)) == 1


def plural(n):
    if re.search(r"(s|x|z|ch|sh)$", n):
        return n + "es"
    if re.search(r"[^aeiou]y$", n):
        return n[:-1] + "ies"
    return n + "s"


def third_person(v):
    if re.search(r"(s|x|z|ch|sh|[^aeiou]o)$", v):
        return v + "es"
    if re.search(r"[^aeiou]y$", v):
        return v[:-1] + "ies"
    return v + "s"


def past(v):
    if v.endswith("e"):
        return v + "d"
    if re.search(r"[^aeiou]y$", v):
        return v[:-1] + "ied"
    if ends_cvc(v):
        return v + v[-1] + "ed"
    return v + "ed"


def gerund(v):
    if v.endswith("ie"):
        return v[:-2] + "ying"
    if v.endswith("e") and not re.search(r"(ee|ye|oe)$", v) and len(v) > 2:
        return v[:-1] + "ing"
    if ends_cvc(v):
        return v + v[-1] + "ing"
    return v + "ing"


def syllables(w):
    """Vowel groups, not counting a final silent e: "large" -> 1, "happy" -> 2."""
    return len(re.findall(r"[aeiouy]+", re.sub(r"(?<=[^aeiouy])e$", "", w)))


def comparatives(a):
    """Regular (-er, -est) for a short adjective, or None if it takes "more"/"most"."""
    n = syllables(a)
    if n == 1 and not a.endswith("e"):
        stem = a + a[-1] if ends_cvc(a) else a
        return stem + "er", stem + "est"
    if n == 1:
        return a + "r", a + "st"
    if n == 2 and re.search(r"[^aeiou]y$", a):
        return a[:-1] + "ier", a[:-1] + "iest"
    return None


def main(moby_path, wn_dir, out_dir):
    curated = read_curated()
    verb_exc = read_exc(os.path.join(wn_dir, "verb.exc"))
    noun_exc = read_exc(os.path.join(wn_dir, "noun.exc"))
    adj_exc = read_exc(os.path.join(wn_dir, "adj.exc"))
    irregular_verbs = {lemma for lemmas in verb_exc.values() for lemma in lemmas}
    irregular_nouns = {lemma for lemmas in noun_exc.values() for lemma in lemmas}
    # Lemmas whose forms the curated list already gives: don't generate more.
    curated_tags = {}
    for readings in curated.values():
        for lemma, tags in readings:
            curated_tags.setdefault(lemma, set()).update(t for tag in tags for t in tag.split("+"))
    curated_verbs = {l for l, t in curated_tags.items() if t & {"VBD", "VBN", "VBZ", "VBG"}}
    curated_nouns = {l for l, t in curated_tags.items() if "NNS" in t}

    # word -> lemma -> set of tags
    out = {}

    def add(word, lemma, *tags):
        if WORD.match(word) and word not in curated:
            out.setdefault(word, {}).setdefault(lemma, set()).update(tags)

    with open(moby_path, encoding="mac_roman") as f:
        for line in f:
            line = line.rstrip("\r\n")
            if "\\" not in line:
                continue
            word, codes = line.rsplit("\\", 1)
            if not WORD.match(word) or len(word) < 2:
                continue
            cap = word[0].isupper()
            for c in codes:
                if c == "N":
                    add(word, word, "NNP" if cap else "NN")
                    if not cap and word not in irregular_nouns and word not in curated_nouns:
                        add(plural(word), word, "NNS")
                elif c == "p":
                    add(word, word, "NNPS" if cap else "NNS")
                elif c in "Vti" and not cap and word not in curated_verbs:
                    add(word, word, "VB", "VBP")
                    add(third_person(word), word, "VBZ")
                    add(gerund(word), word, "VBG")
                    if word not in irregular_verbs:
                        add(past(word), word, "VBD", "VBN")
                elif c == "A":
                    add(word, word, "JJ")
                elif c == "v":
                    add(word, word, "RB")
                elif c == "C":
                    add(word, word, "CC")
                elif c == "P":
                    add(word, word, "IN")
                elif c == "!":
                    add(word, word, "UH")
                elif c in "DI":
                    add(word, word, "DT")

    for form, lemmas in verb_exc.items():
        for lemma in lemmas:
            if form.endswith("ing"):
                add(form, lemma, "VBG")
            else:
                add(form, lemma, "VBD", "VBN")
    for form, lemmas in noun_exc.items():
        for lemma in lemmas:
            if form != lemma:
                add(form, lemma, "NNS")
    for form, lemmas in adj_exc.items():
        for lemma in lemmas:
            if form.endswith("est"):
                add(form, lemma, "JJS")
            elif form.endswith("er") or form != lemma:
                add(form, lemma, "JJR")

    # Regular comparatives, for short adjectives without irregular ones: one syllable
    # ("taller"), or two ending in -y that aren't also nouns ("happier", not "jettier").
    # A form that's already a word ("number" from "numb") is left alone.
    irregular_adjs = {lemma for lemmas in adj_exc.values() for lemma in lemmas}
    adjs = [w for w, ls in out.items() if any("JJ" in ls[l] for l in ls if l == w)]
    for adj in sorted(adjs):
        noun = any(t.startswith("NN") for t in out[adj].get(adj, ()))
        if adj in irregular_adjs or not re.fullmatch(r"[a-z]+", adj):
            continue
        forms = comparatives(adj)
        if forms and noun and syllables(adj) > 1:
            continue
        if forms:
            er, est = forms
            if er not in out and er not in curated:
                add(er, adj, "JJR")
            if est not in out and est not in curated:
                add(est, adj, "JJS")

    for word, readings in curated.items():
        for lemma, tags in readings:
            out.setdefault(word, {}).setdefault(lemma, set()).update(tags)

    with open(os.path.join(out_dir, "lexicon.txt"), "w", encoding="utf-8", newline="\n") as w:
        write_lexicon(w, out)
    with open(os.path.join(out_dir, "inflections.txt"), "w", encoding="utf-8", newline="\n") as w:
        write_inflections(w, out)


HEADER = (
    "# GENERATED by tools/lexicon/generate.py from Moby Part-of-Speech (public domain),\n"
    "# WordNet 3.1 exception lists, and tools/lexicon/curated.txt. Don't edit by hand:\n"
    "# change curated.txt and regenerate. See data/en/SOURCES.md for the licenses.\n"
)
TAG_ORDER = {t: i for i, t in enumerate(
    "CC CD DT EX FW IN JJ JJR JJS LS MD NN NNS NNP NNPS PDT POS PRP PRP$ RB RBR RBS RP SYM TO UH "
    "VB VBD VBG VBN VBP VBZ WDT WP WP$ WRB".split())}
# The tags of the inflection transforms (docs/rules.md § Templates).
INFLECTION_TAGS = ["NN", "NNS", "VB", "VBD", "VBG", "VBN", "VBZ"]


def by_bytes(s):
    return s.encode("utf-8")


def write_lexicon(w, out):
    w.write("# Gramblit lexicon: word<TAB>lemma<TAB>TAG[,TAG...] (docs/text-model.md § Lexicon).\n")
    w.write(HEADER)
    for word in sorted(out, key=by_bytes):
        for lemma in sorted(out[word], key=by_bytes):
            tags = sorted(out[word][lemma], key=lambda t: (TAG_ORDER.get(t.split("+")[0], 99), t))
            w.write(f"{word}\t{lemma}\t{','.join(tags)}\n")


def write_inflections(w, out):
    """(lowercase lemma, tag) -> the first word, in lexicon order, with that reading."""
    first = {}
    for word in sorted(out, key=by_bytes):
        for lemma, tags in out[word].items():
            for tag in tags:
                if tag in INFLECTION_TAGS:
                    first.setdefault((lemma.lower(), tag), word)
    w.write("# Gramblit inflection index: lemma<TAB>TAG<TAB>word, for {N:plural} and friends.\n")
    w.write(HEADER)
    for lemma, tag in sorted(first, key=lambda k: (by_bytes(k[0]), by_bytes(k[1]))):
        w.write(f"{lemma}\t{tag}\t{first[(lemma, tag)]}\n")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
