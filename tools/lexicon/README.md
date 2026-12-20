# Lexicon generator

`generate.py` builds `data/en/lexicon.txt` and `data/en/inflections.txt` from three inputs.
It also writes the `irregular-forms` rule, `data/en/rules/irregular-forms.toml`: the regular *-ed* forms of the curated irregular verbs (*runned*) and the regular plurals of a short list of irregular nouns (*childs*), of the nouns in `CLASSICAL_ONLY_PLURAL` (*criterions*), and of the nouns in `NO_PLURAL_NOUNS` (*informations*, *sheeps*), plus a few errors no suffix rule makes (*brang*), leaving out any that are real words (`REAL_WORDS` lists those the lexicon lacks, such as *leaded*).
The outputs are committed; the build never runs this script or touches the network.
See [docs/text-model.md § Lexicon](../../docs/text-model.md#lexicon) for the file format and how Gramblit searches it.

## Inputs

| Input | Where | SHA-256 of the file used |
|---|---|---|
| Moby Part-of-Speech (`mobypos.txt`, public domain) | Project Gutenberg ebook 3203, `files/mobypos.txt` (for example `https://gutenberg.pglaf.org/3/2/0/3203/files/mobypos.txt`) | `cc81458b820a36253fbeb8106045166a345209d0fbf4cbfc20be2b189f24af82` |
| WordNet 3.1 database (`wn3.1.dict.tar.gz`) | `https://wordnetcode.princeton.edu/wn3.1.dict.tar.gz` | `3f7d8be8ef6ecc7167d39b10d66954ec734280b5bdcd57f7d9eafe429d11c22a` |
| `curated.txt` | this directory | — |

Only WordNet's `verb.exc`, `noun.exc`, and `adj.exc` are read.

## Regenerating

```sh
mkdir -p /tmp/lexsrc/wn && cd /tmp/lexsrc
# download the two files above, check their SHA-256, then:
tar -xzf wn3.1.dict.tar.gz -C wn
cd -   # back to the repo root
python3 tools/lexicon/generate.py /tmp/lexsrc/mobypos.txt /tmp/lexsrc/wn/dict data/en
tools/check.sh
```

To fix a word's tags, edit `curated.txt` (same format as the lexicon) and regenerate.
An uncountable noun, or one whose plural is the same word, goes in `NO_PLURAL_NOUNS`, so it gets no generated plural.
A noun in WordNet's `noun.exc` also gets its regular plural unless its exception plural matches `NATIVE_IRREGULAR_PLURAL` (*calves*, *men*) or the noun is in `CLASSICAL_ONLY_PLURAL` (*criterion*, *stimulus*); inflection transforms prefer the regular plural.
The regular plurals of `CLASSICAL_ONLY_PLURAL` nouns (*criterions*), and an *-s* on their plurals (*criterias*), go in the `irregular-forms` rule.
A verb whose past tense and participle equal its base (*cost*, *hurt*) goes in `ZERO_PAST_VERBS` in `generate.py` instead: WordNet's `verb.exc` leaves those out, so they'd get no past reading.
An irregular verb that's a curated verb plus a prefix in `VERB_PREFIXES` (*overcome*, *outrun*) gets the root's base-form past readings automatically.
A curated word keeps exactly the readings listed there, and the generator doesn't add forms for a curated lemma.
