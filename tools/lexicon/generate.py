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

# Verbs whose past tense and participle are the same as the base form ("It cost a lot").
# WordNet's exception list only has forms that differ from the base, so without this they'd
# get no past reading at all. Any regular "-ed" form Moby or WordNet gives is kept.
ZERO_PAST_VERBS = [
    "bet", "bid", "broadcast", "burst", "cast", "cost", "fit", "forecast", "hurt", "knit",
    "offset", "outbid", "overcast", "preset", "quit", "recast", "reset", "rid", "shed", "slit",
    "split", "spread", "sublet", "thrust", "typeset", "undercut", "upset", "wed",
]

# Prefixes that make a new verb from an old one ("overcome", "upset"), for verbs that take
# their root's past readings.
VERB_PREFIXES = {"be", "cross", "fore", "in", "inter", "mis", "out", "over", "re", "under", "up"}

# Nouns with no plural: uncountable ones ("information") and ones whose plural is the same
# word ("sheep"). They get no generated plural, and their regular plural ("informations",
# "sheeps") goes in the irregular-forms rule.
NO_PLURAL_NOUNS = [
    "advice", "aircraft", "baggage", "clothing", "cutlery", "deer", "equipment", "feedback",
    "furniture", "garbage", "hardware", "homework", "housework", "information", "jewellery",
    "jewelry", "knowledge", "luggage", "machinery", "merchandise", "moose", "offspring",
    "rubbish", "scenery", "sheep", "software", "spacecraft", "wildlife",
]

# A WordNet noun.exc plural matching one of these is the noun's only plural, so the noun gets
# no regular one ("calves", not "calfs"). Other exception plurals are mostly Latin or Greek
# ones whose regular forms are also right ("cactuses", "formulas", "brothers").
NATIVE_IRREGULAR_PLURAL = re.compile(r"(ves|men|[^s]ses|xes|oes|eet|eeth|eese|ice|children|oxen)$")

# Latin and Greek nouns whose classical plural is their only right one ("criteria", not
# "criterions"). They get no regular plural, and it goes in the irregular-forms rule.
# Nouns whose regular plural is also right ("formulas", "cactuses", "indexes") stay off.
CLASSICAL_ONLY_PLURAL = [
    "addendum", "alga", "alumna", "alumnus", "bacillus", "bacterium", "corpus", "criterion",
    "datum", "erratum", "genus", "larva", "locus", "matrix", "nucleus", "ovum", "phenomenon",
    "phylum", "quantum", "stimulus", "stratum", "vertebra", "vertex",
]


# Verbs that WordNet's verb.exc lists only with a doubled final consonant ("cancelled",
# "travelled"), whose single-consonant forms are the American ones ("canceled"). They also get
# the regular forms. Verbs ending in "l" are found automatically, less those stressed on the
# last syllable, which double in American English too ("compelled", "controlled").
US_SINGLE_CONSONANT = {"bias", "benefit", "worship"}
# Verbs with a regular past as well as the irregular one WordNet lists ("burned" and "burnt",
# "dived" and "dove"). They also get the regular forms.
DUAL_PAST_VERBS = {
    "burn", "dive", "dream", "dwell", "kneel", "lean", "leap", "learn", "plead", "prove",
    "smell", "spell", "spill", "spoil",
}
STRESS_FINAL_L = {
    "annul", "appal", "cabal", "canal", "compel", "control", "corral", "decontrol",
    "disannul", "dispel", "distil", "enrol", "enthral", "excel", "expel", "extol", "fulfil",
    "gel", "impel", "instal", "marcel", "pal", "patrol", "propel", "rappel", "rebel", "repel",
}
# Moby lists thousands of inflected forms as base verbs ("canceled", "abated"), which would
# give them present readings and forms such as "canceleding". A Moby verb ending in "-ed" or
# "-ing" that is a regular or WordNet form of another verb gets no verb readings of its own,
# except these, which are base verbs that only look like forms ("feed", not "fee" + "-ed").
BASE_VERBS_LIKE_FORMS = {"feed", "sting", "weed"}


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
    exc_forms = {}
    for form, lemmas in verb_exc.items():
        for lemma in lemmas:
            exc_forms.setdefault(lemma, []).append(form)
    us_regular = {v for v, forms in exc_forms.items()
                  if all(f in (v + v[-1] + "ed", v + v[-1] + "ing") for f in forms)
                  and ((re.search(r"[aeiou]l$", v) and v not in STRESS_FINAL_L)
                       or v in US_SINGLE_CONSONANT)}
    us_regular |= DUAL_PAST_VERBS

    def regular_past(v):
        return v not in irregular_verbs or v in us_regular
    # Nouns whose exception plural is their only one; the rest also get a regular plural.
    irregular_nouns = {lemma for form, lemmas in noun_exc.items() for lemma in lemmas
                       if form == lemma or NATIVE_IRREGULAR_PLURAL.search(form)}
    irregular_nouns.update(CLASSICAL_ONLY_PLURAL)
    # Lemmas whose forms the curated list already gives: don't generate more.
    curated_tags = {}
    for readings in curated.values():
        for lemma, tags in readings:
            curated_tags.setdefault(lemma, set()).update(t for tag in tags for t in tag.split("+"))
    curated_verbs = {l for l, t in curated_tags.items() if t & {"VBD", "VBN", "VBZ", "VBG"}}
    curated_nouns = {l for l, t in curated_tags.items() if "NNS" in t}
    # Curated plurals ("women"): Moby lists some as nouns, but they take no further plural.
    curated_plurals = {w for w, rs in curated.items() if any("NNS" in tags for _, tags in rs)}

    # word -> lemma -> set of tags
    out = {}

    def add(word, lemma, *tags):
        if WORD.match(word) and word not in curated:
            out.setdefault(word, {}).setdefault(lemma, set()).update(tags)

    with open(moby_path, encoding="mac_roman") as f:
        moby = []
        for line in f:
            line = line.rstrip("\r\n")
            if "\\" not in line:
                continue
            word, codes = line.rsplit("\\", 1)
            if WORD.match(word) and len(word) >= 2:
                moby.append((word, codes))
    moby_verbs = {w for w, codes in moby if not w[0].isupper() and set(codes) & set("Vti")}
    # WordNet also lists archaic or variant forms ("addrest", "co-ordinated"), so a verb whose
    # regular past Moby lists as a verb keeps it ("addressed"). Not for short verbs, whose
    # regular past may be another word ("seed", "feed").
    us_regular |= {v for v in irregular_verbs & moby_verbs
                   if len(v) >= 4 and v not in curated_verbs and past(v) in moby_verbs}
    verb_forms = {}
    for v in moby_verbs:
        for form in [gerund(v)] + ([past(v)] if regular_past(v) else []):
            verb_forms.setdefault(form, set()).add(v)
    for form, lemmas in verb_exc.items():
        verb_forms.setdefault(form, set()).update(lemmas)
    not_base = {w for w in moby_verbs
                if w.endswith(("ed", "ing")) and verb_forms.get(w, set()) - {w}
                and w not in BASE_VERBS_LIKE_FORMS}

    for word, codes in moby:
        cap = word[0].isupper()
        for c in codes:
            if c == "N":
                add(word, word, "NNP" if cap else "NN")
                # Not for a word that's already an irregular plural ("men", "children").
                if (not cap and word not in irregular_nouns and word not in curated_nouns
                        and word not in noun_exc and word not in curated_plurals
                        and word not in NO_PLURAL_NOUNS):
                    add(plural(word), word, "NNS")
            elif c == "p":
                add(word, word, "NNPS" if cap else "NNS")
            elif (c in "Vti" and not cap and word not in curated_verbs
                  and word not in not_base):
                add(word, word, "VB", "VBP")
                add(third_person(word), word, "VBZ")
                add(gerund(word), word, "VBG")
                if regular_past(word):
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

    for verb in ZERO_PAST_VERBS:
        if verb not in curated_verbs:
            add(verb, verb, "VB", "VBP", "VBD", "VBN")
            add(third_person(verb), verb, "VBZ")
            add(gerund(verb), verb, "VBG")

    # An irregular verb built on a curated one shares its root's past readings of the base
    # form: "overcome" is a participle like "come", "upset" a past like "set".
    base_pasts = {}
    for lemma, readings in ((w, curated[w]) for w in curated):
        for l, tags in readings:
            if l == lemma:
                base_pasts.setdefault(lemma, set()).update(t for t in tags if t in ("VBD", "VBN"))
    for verb in sorted(irregular_verbs):
        if verb in curated or "VB" not in out.get(verb, {}).get(verb, ()):
            continue
        for root, tags in base_pasts.items():
            prefix = verb[: -len(root)]
            if (tags and verb.endswith(root) and prefix
                    and (prefix in VERB_PREFIXES
                         or (prefix.endswith("-") and prefix != root + "-"))):
                add(verb, verb, *sorted(tags))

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
            # A word listed as its own lemma ("customer", "interest") is one WordNet's
            # stemmer must leave alone, not a comparative.
            if form == lemma:
                continue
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
        # Moby lists some comparatives as plain adjectives ("drier"): don't inflect them again.
        if any(t in ("JJR", "JJS") for tags in out[adj].values() for t in tags):
            continue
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
    with open(os.path.join(out_dir, "rules", "irregular-forms.toml"), "w", encoding="utf-8",
              newline="\n") as w:
        write_irregular_rule(w, out)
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


# Common nouns with irregular plurals. WordNet's noun.exc is mostly Latin plurals whose
# regular forms are also right ("cactuses"), so the list is by hand.
IRREGULAR_NOUNS = ["man", "woman", "child", "foot", "tooth", "goose", "mouse", "louse", "ox"]
# Over-regularized forms that no suffix rule produces.
# ("thunk" is a real word, and "snuck" is standard in American English.)
EXTRA_WRONG = {"brang": "bring", "brung": "bring"}
# Real words that the generated forms would hit but that the lexicon lacks.
REAL_WORDS = {"leaded", "mens", "teared"}


def irregular_verbs_curated():
    """Lemmas of the curated "# Irregular verbs" section, in file order."""
    text = open(os.path.join(HERE, "curated.txt"), encoding="utf-8").read()
    section = text.split("\n# Irregular verbs\n", 1)[1].split("\n# ", 1)[0]
    lemmas = []
    for line in section.splitlines():
        if "\t" in line:
            lemma = line.split("\t")[1]
            if lemma not in lemmas:
                lemmas.append(lemma)
    return lemmas


def write_irregular_rule(w, out):
    """The `irregular-forms` rule: regular forms of irregular verbs and nouns ("runned",
    "childs"), each with the right forms. A form that's a real word ("seed", "lied") is
    left out."""
    def forms(lemma, tag):
        return sorted(word for word, ls in out.items()
                      if word.islower() and tag in ls.get(lemma, ()))

    def doubled(v):
        """"forget" -> "forgetted": the doubling some writers apply to any final CVC."""
        if re.search(r"[^aeiou][aeiou][b-df-hj-np-tvz]$", v) and not ends_cvc(v):
            return v + v[-1] + "ed"
        return None

    entries = {}
    for lemma in irregular_verbs_curated():
        right = forms(lemma, "VBD") + [f for f in forms(lemma, "VBN") if f not in forms(lemma, "VBD")]
        if not right:
            continue
        for wrong in (past(lemma), doubled(lemma)):
            if wrong and wrong not in out and wrong not in REAL_WORDS and wrong not in right:
                entries.setdefault(wrong, right)
    for wrong, lemma in EXTRA_WRONG.items():
        right = forms(lemma, "VBD") + [f for f in forms(lemma, "VBN") if f not in forms(lemma, "VBD")]
        if wrong not in out:
            entries[wrong] = right
    for noun in NO_PLURAL_NOUNS:
        wrong = plural(noun)
        if wrong not in out and wrong not in REAL_WORDS:
            entries.setdefault(wrong, [noun])
    for noun in CLASSICAL_ONLY_PLURAL:
        right = forms(noun, "NNS")
        # "criterions", and an -s on a plural in -a or -i ("criterias", "stimulis").
        for wrong in [plural(noun)] + [r + "s" for r in right if r[-1] in "ai"]:
            if wrong not in out and wrong not in REAL_WORDS and wrong not in right:
                entries.setdefault(wrong, right)
    for noun in IRREGULAR_NOUNS:
        right = forms(noun, "NNS")
        for wrong in [plural(noun)] + [plural(r) for r in right]:
            if wrong not in out and wrong not in REAL_WORDS and wrong not in right:
                entries.setdefault(wrong, right)

    single = {k: v for k, v in entries.items() if len(v) == 1}
    several = {k: v for k, v in entries.items() if len(v) > 1}
    for must in ["runned", "catched", "childs", "brang", "criterions"]:
        assert must in entries, must

    def phrases(d):
        return "".join(
            "  [" + ", ".join(f'"{x}"' for x in [k] + v) + "],\n" for k, v in sorted(d.items()))

    w.write("# GENERATED by tools/lexicon/generate.py from tools/lexicon/curated.txt and the\n"
            "# generated lexicon. Don't edit by hand: change the generator and regenerate.\n"
            "# See docs/rules.md for the format and docs/rule-catalog.md for the list.\n\n")
    w.write('[meta]\nname = "irregular-forms"\nformat = 1\nlanguage = "en"\n\n')
    w.write('[[rule]]\nid = "irregular-forms"\ncategory = "grammar"\nseverity = "error"\n'
            'message = "\\"{0}\\" is irregular: use \\"{suggestion}\\"."\n'
            'description = "A regular -ed or -s ending on a verb or noun whose past tense or '
            'plural is irregular (\\"runned\\", \\"childs\\", \\"feets\\"), or a common '
            'non-standard past (\\"brang\\")."\n\n')
    w.write("# One right form: safe to fix.\n[[rule.variant]]\nfixable = true\nphrases = [\n")
    w.write(phrases(single))
    w.write(']\nexamples = [\n'
            '  { bad = "She catched the ball.", fix = "She caught the ball." },\n'
            '  { bad = "Two childs played.", fix = "Two children played." },\n'
            '  { good = "She caught the ball." },\n'
            ']\n\n')
    w.write("# A past tense and a participle: the writer has to pick.\n[[rule.variant]]\n"
            "phrases = [\n")
    w.write(phrases(several))
    w.write(']\nexamples = [\n'
            '  { bad = "He runned home.", fix = "He ran home." },\n'
            '  { good = "He ran home." },\n'
            '  { good = "We seed the lawn in spring." },\n'
            ']\n')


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
    """(lowercase lemma, tag) -> the first word, in lexicon order, with that reading; for a
    plural, the regular one when the noun has it ("brothers", not "brethren")."""
    first = {}
    for word in sorted(out, key=by_bytes):
        for lemma, tags in out[word].items():
            for tag in tags:
                if tag in INFLECTION_TAGS:
                    first.setdefault((lemma.lower(), tag), word)
    for (lemma, tag), word in first.items():
        regular = plural(lemma)
        if tag == "NNS" and word != regular and "NNS" in out.get(regular, {}).get(lemma, ()):
            first[(lemma, tag)] = regular
    w.write("# Gramblit inflection index: lemma<TAB>TAG<TAB>word, for {N:plural} and friends.\n")
    w.write(HEADER)
    for lemma, tag in sorted(first, key=lambda k: (by_bytes(k[0]), by_bytes(k[1]))):
        w.write(f"{lemma}\t{tag}\t{first[(lemma, tag)]}\n")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
