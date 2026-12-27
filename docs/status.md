# Status

Project tracking, not spec.
The spec describes the target behavior.
This file records how much of it exists.
Update it in the same commit as the work.

## Milestones

Stages are ordered by dependency.
Each one ends with a binary that builds and passes the AGENTS.md checks.

- [x] 0. Workspace skeleton: crates, module stubs, `deny.toml`, `tools/check.sh`, `cargo-deny` in the Dockerfile
- [x] 1. Diagnostic model, line/column, sort/dedup, formatters, `apply_fixes`, diff formatter ([output.md](output.md))
- [x] 2. Text pipeline for plain text: offset map, paragraphs, sentences, tokens ([text-model.md](text-model.md#sentences-and-tokens))
- [x] 3. Hand-curated seed lexicon and tag guessing ([text-model.md](text-model.md#lexicon))
- [x] 4. Rule engine: loading, patterns, phrases, regex, variants, templates, `Checker`, `--test-rules`, first rules, basic CLI ([rules.md](rules.md))
- [x] 5. Disambiguation rules ([text-model.md](text-model.md#disambiguation-rules))
- [x] 6. Starter rule set, builtins, catalog test ([rule-catalog.md](rule-catalog.md))
- [x] 7. Config resolution, profiles, discovery, `--check-config`, `--print-config` ([config.md](config.md))
- [x] 8. The rest of the CLI switches and exit codes ([cli.md](cli.md))
- [x] 9. Inline directives ([config.md](config.md#inline-directives))
- [x] 10. Markup filters: markdown, html, latex ([architecture.md](architecture.md#markup-filters))
- [x] 11. Spelling backend ([spelling.md](spelling.md))
- [x] 12. `--diff` / `--write` ([cli.md](cli.md#fixing))
- [x] 13. Lexicon generator from Moby POS and WordNet (`tools/`)
- [x] 14. Golden tests for every format, and the performance targets ([architecture.md](architecture.md#performance-targets))
- [x] 15. Rule coverage: broad tag-driven rules for common errors ([rule-catalog.md](rule-catalog.md))
  - [x] a. Regression guard: all-rules example test, `errors.txt` and `clean.txt` golden cases ([architecture.md](architecture.md#testing))
  - [x] b. Pattern language: `pos_not`, `subject`/`object` transforms
  - [x] c. Lexicon: regular comparatives, indefinite pronouns, noun-reading gaps
  - [x] d. Pronoun case: `object-pronoun-subject` broadened, `subject-pronoun-object`, `who-whom`
  - [x] e. Agreement: `subject-verb-basic` broadened, `noun-verb-agreement`, `determiner-noun-agreement`, `there-is-are`, `less-fewer`
  - [x] f. Verb forms: `verb-form`, `double-comparative`, generated `irregular-forms`
  - [x] g. Confusables: broadened possessive/contraction rules, `whose-whos`, `to-too`, `supposed-to`, `double-negative`, common misspellings
- [x] 16. Rule coverage, round 2: misses found in sample paragraphs
  - [x] a. Pattern language: `clause_start`, `sentence_end`; agreement rules check every clause, not just sentence starts ([rule-patterns.md](rule-patterns.md#token-patterns))
  - [x] b. Broader existing rules: a pronoun subject starting a new clause after a comma; *it's*/*its*, possessive + adverb, *there* + noun, *too ADJ to*, gerund subjects, *peoples*
  - [x] c. New rules: `despite-of`, `compound-verb`, `if-would-have`, `resumptive-pronoun`, `unclosed-relative-clause`, `dangling-modifier`, `comma-splice`, `missing-final-period`
  - [x] d. Spelling suggestions try regular-inflection repairs first (*technologys* → *technologies*)
- [x] 17. Rule coverage, round 3: generated error and clean sentences
  - [x] a. 95 new `errors.txt` lines and 190 new `clean.txt` sentences; two false positives fixed (subjunctive *were*, *All he did was complain*)
  - [x] b. Pattern language: `verb_number` key, `singular_verb`/`plural_verb` transforms; agreement rules go from 40 variants to 10 ([rule-patterns.md](rule-patterns.md#token-patterns))
  - [x] c. `clause_start` after an introductory phrase and comma (*Yesterday, the students was*)
  - [x] d. Agreement: prepositional phrases after the head noun, subject relatives, inverted questions, *one of my friend*, *There's three*, *Us students*
  - [x] e. Disambiguation: a verb after a clause-initial subject pronoun; lexicon past readings for zero-past and prefixed verbs (*cost*, *overcome*)
  - [x] f. `verb-form`: *be* + plain verb (*I am agree*)
  - [x] g. Confusables: *a hour*, *an university*, *You're car*, *There going*, *to many*, *can't hardly*, *the most easiest*, *invited my wife and I*; new rule `apostrophe-plural`; spelling yields before duplicates are dropped
  - [x] h. Disambiguation: after *this/that/each*, a plural-noun/-s-verb word is the verb (*Since this computes*, *The dogs that barks*)
- [x] 18. Rule coverage, round 4: technical prose
  - [x] a. 50 new `errors.txt` lines and 160 new `clean.txt` sentences, mostly technical prose
  - [x] b. False positives: noun compounds (*savings accounts earn*), *each … and each … has*, *this functions to work* regression
  - [x] c. Agreement: bare plural subjects (*Arrays decays*), compounds before a prepositional phrase, *neither of these*, noun do-questions, *he/she/it were*; lexicon: *hers*, *ours*, *yours*, *theirs*
  - [x] d. `less-fewer` with nouns that are also verbs (*less bugs*); *every bytes counts*
- [x] 19. Rule coverage, round 5: fiction, business, academic, casual
  - [x] a. 59 new `errors.txt` lines and 66 new `clean.txt` sentences; dialogue (*"Stop!" she said*) no longer splits before the lowercase word
  - [x] b. `clause_start` after *which*, *who*, *whom*
  - [x] c. Agreement: *everyone in the office*, *the number of*, quantity + *of* + mass noun, *each of … need*, *either/neither … or/nor*, name + *, who*, adjective + bare plural subject, *we looks forward*
- [x] 20. Rule coverage, round 6: the first `auto-fix` run
  - [x] a. 100 new `errors.txt` lines, 61 caught before and 85 after; 30 new `clean.txt` sentences
  - [x] b. Lexicon: regular plurals for WordNet exception nouns (*brothers*, *cameras*), no plural for uncountable nouns (*informations* is now an `irregular-forms` error), 33 more curated irregular verbs (*could have swore*)
  - [x] c. New rules: `noun-and-verb`, `lets-lets`, `affect-effect`, `weather-whether`, `discuss-about`
  - [x] d. Broader rules: *Its time to*, *all of it's leaves*, *your right*, *Their coming over*, *over their.*, *more expensive then*, *Don't loose hope*, *didn't saw*, *Did they finished*, *She will calls*, *My sister always forget*, *these information*
- [x] 21. Rule coverage, round 7: the second `auto-fix` run
  - [x] a. 100 new `errors.txt` lines, 77 caught before and 88 after; 40 new `clean.txt` sentences
  - [x] b. Broader rules: *If your tired,*, *find you're keys*, *left there backpacks*, *I don't think there coming*, *and than went*, *spent to much*, *How will this effect my*, *My neighbor's kids plays*, *the broken headlights belong*, *Our dog always bark*, *There's a lot of reasons*
  - [x] c. *your/their/its back* is the noun unless a cue says *returned* (*I hope your back soon*)
  - [x] d. Misspellings are remembered for the run, so each distinct unknown word goes to the backend once
- [x] 22. Review fixes after round 7
  - [x] a. Lexicon: classical-only plurals (*criteria*, *phenomena*, *stimuli*); *criterions* is now an `irregular-forms` error
  - [x] b. False positives: *took its time to*, *enjoyed their singing*, *affect that decision*, *switch to loose clothing*, *discussed about twenty*, *than him and than the others*
- [x] 23. Rule coverage, round 8: the third `auto-fix` run
  - [x] a. 100 new `errors.txt` lines, 63 caught before and 88 after; 84 new `clean.txt` sentences
  - [x] b. Lexicon: no base-verb readings for Moby's inflected forms (*was canceled* was flagged as *be* + a plain verb); regular forms for *canceled*, *spelled*, *dreamed*, *addressed*; *customer*, *number*, *interest* are no longer comparatives; *laying*, *kindest*, the noun *move*
  - [x] c. `clause_start`: a word after a determiner or preposition isn't a finite verb (*After the long meeting…, the managers was*)
  - [x] d. New rules: `missing-be` (*He going*, *She very busy*), `missing-to` (*go the park*, *explained me how*)
  - [x] e. Broader rules: *Everyone on the team agree*, *My brother, who …, come*, *the instructions on the back of the box doesn't*, *Do your sister still work*, *can't believed*, *have to returned*, *an UX*, *Its getting late*, *Is that you're dog?*, *Me to!*, *loose track*, *Whose ready*, *will effect small businesses*, *my husband or I*, *gave Tom and I a raise*, *an advice*, *Many of my friend*, *Every students must*, *Here's the papers*
- [x] 24. Rule coverage, round 9: the fourth `auto-fix` run
  - [x] a. 100 new `errors.txt` lines, 47 caught before and 82 after; 51 new `clean.txt` lines
  - [x] b. New rules: `lay-lie`, `breath-breathe`, `quite-quiet`, `were-where`, `advice-advise`, `worse-worst`, `ing-ed-adjective`
  - [x] c. Broader rules: *a A on the test*, *How much do this jacket cost*, *What does your parents think*, *Does anybody knows*, *Who want*, *Every one of … are*, *together with … are*, *The cookies she baked was*, two prepositional phrases after a singular head, *There isn't any eggs*, *There has been many*, *must to*, *looking forward to see*, *enjoys to read*, *going to buying*, *sure your okay*, *for you're help*, *sold they're house*, *who's phone this is*, *didn't effect*, *My belt is lose*, *want go*, *listens music*, *talk you about*, *Myself and John*, *many money*, *a good news*
  - [x] d. False positives: *an A on the test*, *an F*
- [x] 25. Rule coverage, round 10: the fifth `auto-fix` run
  - [x] a. 100 new `errors.txt` lines, 78 caught before and 92 after; 24 new `clean.txt` lines
  - [x] b. New rule: `will-in-time-clause` (*when I will get home*)
  - [x] c. Broader rules: *My sister work at*, *Everybody in my family love pizza*, *Is your parents coming*, *I hope you has*, *Can you sent*, *gave Maria and I extra credit*, *Is this you're coat?*, *see you're new house*, *Thanks for you help*, *left they're toys*, *over their by the fence*, *with you to.*, *We use to go*, *likes to lay in the sun*
  - [x] d. False positive: *My sister works at the hospital on weekends*
- [x] 26. Rule coverage, round 11: the sixth `auto-fix` run
  - [x] a. 100 new `errors.txt` lines, 79 caught before and 95 after; 23 new `clean.txt` lines
  - [x] b. Lexicon: comparative readings for 19 words Moby lists as other words (*warmer*, *cooler*, *cleaner*, *closer*, *quieter*)
  - [x] c. Broader rules: *How long have she*, *What was they*, *Why is the kids*, *Where is the keys*, *what time it start*, *The police is*, *Everyone of us have*, *The baby cry every*, *There is lots of reasons*, *must finished*, *Who did you went with*, *raised it's prices*, *warmer today then yesterday*, *the park, than we got*, *seem to effect him*, *she still don't*, *boring during*
- [x] 27. Review of rounds 9–11: false positives on common correct text fixed in nine rules (*I was worrying about you*, *a turn for the worse last year*, *the friend I wanted to introduce you to.*, *what I could to help*, *Who has the keys?*, *My friend request to her*, *I see you're friends with Bob*), with 41 new `clean.txt` lines; *see you're new house* is a known miss again

## Open to-dos

* Spelling speed: one hunspell process finds every suggestion, at about 20 ms per distinct unknown word.
  A batch `SpellChecker` method spread over several processes would divide that by the number of cores.

* *affect*/*effect*: tags can't tell the noun *affect* or the verb *effect* from the errors, so `affect-effect` only checks clear frames (*the affect of*, *will effect everyone*).
* Compound noun subjects without a second determiner (*My brother and sister is*): *my friend and colleague is* names one person, so number can't be told from tags.
* Agreement across an object relative clause (*The man that I met yesterday were*), or after a subject relative clause with no commas (*The people who work in the office downstairs is*): needs clause structure.
* A missing *be* before a participle or noun (*The game was cancel*, *He is work at a bank*), and *-ing*/*-ed* adjective mix-ups with a subject other than *I* or *we* (*The movie was so bored*).
* *married with*, and a missing article (*She is teacher*): role nouns (*She is president*) take none.
* Compound subjects after an introductory clause (*Although the roads were icy, my sister and her kids still drives*): `clause_start` stops at the first finite verb.
* Mass versus count nouns (*There are a lot of problem*) and notional agreement (*These kind of things happens*, *Who are going*).
* A word with plural-noun and *-s*-verb readings after *this* + a verb (*Does this functions return*) can't be told from a compound (*this savings account*) by tags.
* *This mean that…*: *mean* is also a noun and adjective, so *this* + *mean* stays ambiguous.
* A word mentioned as a word (*Pants is a funny word*) looks like a plural subject; quote or italicize it.
* A noun subject whose verb is also a noun (*a dog bark*, *The analysis reveal*), unless a frequency adverb sits between them (*Our dog always bark*), or whose head is also an adjective (*This paper argue*) isn't checked.
* Tense agreement across coordinated verbs (*He paused, looked back, and keep walking*).
