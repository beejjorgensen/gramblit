# Text Model

How Gramblit turns prose into the sentences and tagged tokens that [rules](rules.md) match against.

* [Sentences and tokens](#sentences-and-tokens)
* [Part-of-speech tags](#part-of-speech-tags)
* [Lexicon](#lexicon)
* [Disambiguation rules](#disambiguation-rules)

## Sentences and tokens

What rules see: **document → prose → paragraphs → sentences → tokens**.

* **Paragraphs:** blank lines, and block-level boundaries reported by the markup filter (headings, list items, table cells, `\par`, `<p>`, and so on).
* **Sentences:** a paragraph is split after `.`, `!`, `?`, or `…` (optionally followed by closing quotes or brackets) when the next thing is whitespace followed by an uppercase letter, a digit, an opening quote, or the end of the paragraph.
  It's also split before a lowercase word, so that `sentence-capital` can flag it, except after an ellipsis (`…` or `...`), when a single `.` follows a one-letter word or a word with periods inside it (`J.`, `p.m.`), or when a `?` or `!` is inside closing quotes, as in dialogue (`"Stop!" she said`).
  There's no split after an abbreviation from `data/en/abbreviations.txt` (e.g. `e.g.`, `Dr.`, `etc.`), compared ignoring case.
  Users can add more in `$CONF/abbreviations.txt`.
  Headings and list items are each their own sentence.
* **Tokens:**
  * *Words*: letters and digits, including internal apostrophes (`don't`, `o'clock`) and internal hyphens (`well-known`).
    Contractions stay **one token**.
    Their tags in the lexicon are joined with `+` (e.g. `don't` → `VBP+RB`, `it's` → `PRP+VBZ`).
  * *Numbers*: `3`, `3.14`, `1,000`, `42nd`.
    They get the tag `CD` (ordinals get `JJ`).
  * *Punctuation*: each mark is its own token, except `...`, `--`, and `---`, which are one token each.
  * *Opaque*: URLs, email addresses, `@handles`, and file paths.
    They get the tag `SYM` and are never checked for spelling.
  * Whitespace isn't a token.
    Every token records the byte span of its text in the prose.
    The [offset map](architecture.md#markup-filters) turns it into a source span when a diagnostic is made.

## Part-of-speech tags

Gramblit uses the **Penn Treebank** tagset:

`CC CD DT EX FW IN JJ JJR JJS LS MD NN NNS NNP NNPS PDT POS PRP PRP$ RB RBR RBS RP SYM TO UH VB VBD VBG VBN VBP VBZ WDT WP WP$ WRB`, plus Penn's punctuation tags:

| Tag | Marks |
|---|---|
| `.` | `.` `!` `?` `…` |
| `,` | `,` |
| `:` | `:` `;` `-` `--` `---` `...` `–` `—` |
| `(` / `)` | `(` `[` `{` / `)` `]` `}` |
| `"` | every straight or curly quote, `«`, `»`, and `` ` `` |
| `SYM` | any other mark |

A token can carry **several** tags, because Gramblit doesn't guess which one is right.
"Can" is `MD`, `NN`, and `VB`.
A `pos` condition matches if *any* tag left after [disambiguation](#disambiguation-rules) matches.
This keeps the tagger simple and predictable, and authors can tighten matches with disambiguation rules and antipatterns.

Words that aren't in the lexicon get tags guessed from suffix and shape rules in `data/en/guess.toml`: `-ly` → `RB`, `-ed` → `VBD,VBN,JJ`, `-ing` → `VBG,NN,JJ`, `-s` → `NNS,VBZ`, a capitalized word in the middle of a sentence → `NNP`, and `NN` when nothing else applies.
The capitalized rule comes first, then the suffix rules in file order; the first that applies wins.
A guessed word's lemma is the word itself, lowercased unless it's tagged `NNP`.

## Lexicon

The lexicon maps each word to its lemma and possible tags.
It's a plain UTF-8 text file:

```
# word<TAB>lemma<TAB>TAG[,TAG...]
ran	run	VBD
run	run	NN,VB,VBN,VBP
runs	run	NNS,VBZ
don't	do	VBP+RB
```

* Blank lines and lines starting with `#` are ignored.
* A word can appear on more than one line (for different lemmas).
  The lines' tags are combined.
* Lookup takes the word's readings as written, plus its lowercase form's readings when that differs (`Me` is both `NNP` and `PRP`).
  A curly apostrophe (`’`) counts as a straight one.
  For a hyphenated word that isn't found, it tries the last part, and puts the earlier parts back on the lemma (e.g. `super-ran` → `ran`, lemma `super-run`).
* Entries in the user's `$CONF/lexicon.txt` and the project's lexicon add to the bundled lexicon.
  To override a word's tags completely, put `!` at the start of its first line, e.g. `!lead	lead	VB,VBP`.
  That drops what earlier files said about the word; the file's own later lines for it still add.
* An unknown tag is an error, reported with its file, line, and column.
* Inflection transforms (`{N:past}` and so on) work by searching for a word with the same lemma and the target tag.
  The bundled lexicon wins over added files, and among bundled words the first in byte order wins (`dreamed` before `dreamt`), except that a noun's regular plural wins over its other ones (`brothers` before `brethren`).

**Data provenance:** the bundled lexicon (`data/en/lexicon.txt`) is generated ahead of time by a script in the repo (`tools/`) and committed, so builds never need the network.
Its sources:

* The Moby Part-of-Speech list (public domain), mapped to Penn tags.
  Moby lists many inflected forms as base verbs (*canceled*, *abated*); a Moby verb ending in *-ed* or *-ing* that's a form of another verb gets no base readings of its own.
* The WordNet morphological exception lists (WordNet license, BSD-style) for irregular inflections.
  A verb that WordNet lists only with British doubling (*cancelled*), or that has a regular past as well (*burned*, *dreamed*, *addressed*), also gets the regular forms.
  Words WordNet lists as their own lemma (*customer*, *interest*) aren't comparatives.
* Regular inflections generated by rule, including *-er*/*-est* for one-syllable adjectives and two-syllable ones ending in *-y* (*taller*, *happier*).
* Past readings for verbs whose past is the same as the base (*cost*, *hurt*, *quit*), from a list in the generator, since WordNet only lists forms that differ.
  An irregular verb made from a curated one with a prefix (*overcome*, *upset*) also takes its root's base-form past readings.
* A hand-curated list (`tools/lexicon/curated.txt`) of closed-class words (determiners, pronouns including *everyone* and *nothing*, prepositions, modals, contractions), common irregular verbs and the noun readings of those that are also nouns (*work*, *help*), and words the bundled rules need.
  A curated word keeps exactly its curated readings, and a curated lemma's forms aren't generated again.

The generated file is sorted by the bytes of its first field, and a second generated file, `data/en/inflections.txt` (`lemma<TAB>TAG<TAB>word`, sorted by lemma and tag), indexes the forms that inflection transforms need.
Gramblit binary-searches both in place, so loading the bundled lexicon costs nothing at startup.
Files the user adds are parsed into a small table that's searched first for `!` overrides.
See `tools/lexicon/README.md` to regenerate them and `data/en/SOURCES.md` for the licenses.

## Disambiguation rules

`[[disambiguate]]` tables narrow a token's tag set before any rule runs.
They live in the same files as rules, are loaded and replaced by `id` the same way, and run **in load order, in one pass** over every sentence.

| Field | Meaning |
|---|---|
| `id` | Unique kebab-case id (its namespace is separate from rule ids) |
| `pattern` | A [token pattern](rule-patterns.md#token-patterns). Exactly one element must have `mark = true`. |
| `keep` | Tag regex: drop any tags of the marked token that **don't** match |
| `remove` | Tag regex: drop any tags of the marked token that **do** match |
| `set` | Replace the marked token's tags with this comma-separated list |
| `examples` | Optional `{ text = "…", token = "can", tags = "MD" }` cases, checked by `--test-rules`. The text is tagged with every disambiguation rule applied, and the first token with that text must have exactly those tags, in that order. |

Exactly one of `keep`, `remove`, or `set` is required.
If the marked element takes several tokens, the action applies to each.
The bundled tables are in `data/en/rules/disambiguation.toml`, which loads before the other bundled rule files.
If an action would leave a token with no tags, it's skipped.

```toml
[[disambiguate]]
id = "to-verb"
pattern = [ { word = "to" }, { pos = "VB", mark = true } ]
keep = "VB"
examples = [ { text = "I want to run.", token = "run", tags = "VB" } ]

[[disambiguate]]
id = "det-noun"
pattern = [ { pos = "DT|PRP\\$" }, { pos = "NN.*", mark = true } ]
remove = "VB.*|MD"
```
