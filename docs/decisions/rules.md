# Decisions: rules

Append-only log of spec changes about the behavior of bundled rules, and the trade-offs between errors that they settle.
See [README.md](README.md) for how to use the log and the entry format.

## 2026-12-12: Tests for rules working together

Decision: a unit test runs every bundled rule's examples with all default rules on, and the golden cases `errors.txt` and `clean.txt` track what common errors are caught and which correct prose must stay clean.
A rule change that alters either golden file explains the diff in its commit message.
Why: `--test-rules` runs each rule alone, so it can't see one rule breaking another, and new broad rules made that easy to do.
Docs: architecture.md (testing).

## 2026-12-20: Common errors win over rare correct readings in confusable rules

Decision: `then-than` flags *more expensive then*, `their-there-theyre` flags *Their coming over* and a sentence-final *their*, and `noun-and-verb` flags a clause that opens with a noun phrase, then *and* and a past-tense verb (*The dog and went shopping*).
Why: each pattern has a rare correct reading (*it was more expensive then*, the possessive gerund *their coming over was a surprise*), but the error is far more common in real writing.
Where the correct reading is cheap to spot, an antipattern keeps it: a verb after the *-ing* word (*Their coming was*), a noun after it (*their remaining bits*), or a preposition before *their*.
*These kind of things* stays a `good` example of `determiner-noun-agreement`, as before.
Docs: rule-catalog.md (on by default).

## 2026-12-20: "your back" is the noun unless a cue says "returned"

Decision: *back* has noun, adjective, and verb readings as well as the adverb, so the possessive + adverb variants of `its-its`, `your-youre`, and `their-there-theyre` no longer fire on it.
A narrower variant flags *your/their/its back* only before a cue such as *soon*, *again*, or *from* (*I hope your back soon*), or at a sentence end after *glad*, *hope*, or *hear* (*So glad your back!*).
It never fires after a preposition or a verb like *watch* or *turn*.
This refines the 2026-12-20 entry "Common errors win over rare correct readings": here the correct reading (*behind your back*, *arched its back*) is the common one, so it wins.
"I see your back." is ambiguous and is left alone.
Why: *back* was curated as an adverb only, so "He talked behind your back" was flagged as *you're*.
Docs: rule-catalog.md (on by default).

## 2026-12-20: "There's a lot of" + a plural, and "left there" + a noun

Decision: `there-is-are` flags *there is*, *there was*, and *there's* before *a lot of*, *a couple of*, or *a number of* and a plural noun (*There's a lot of reasons* → *There are*).
*leave* is dropped from the verbs after which `their-there-theyre` reads *there* as a place, so *The students left there backpacks* is flagged.
Why: *there's a lot of* + plural is common in speech, but in writing it's one of the most frequent agreement slips, and the mass-noun reading (*There's a lot of work*) stays clean because the noun must be plural.
After *left*, *there* + a plural noun is almost always *their*; the place reading is followed by a time word (*left there early*, *left there years ago*), a preposition, or a name (*left there on Tuesday*), which the existing antipatterns and `pos_not` keep clean.
This refines the 2026-12-20 entry "Common errors win over rare correct readings in confusable rules".
Docs: rule-catalog.md (on by default).

## 2026-12-20: The collective-noun guard applies only to subjects

Decision: `noun-verb-agreement` leaves a plural verb after a collective noun (*The team are*) alone only when the collective noun starts the clause, alone or after a determiner, not when it's inside a prepositional phrase.
Why: the old guard matched anywhere, so *Everyone on the team agree* went unchecked; there the subject is *everyone*, which is always singular.
British usage (*The team are playing well*) stays clean.
Docs: rule-catalog.md (on by default).

## 2026-12-20: `missing-be` and `missing-to`

Decision: two new default-on, fixable grammar rules.
`missing-be` flags a subject pronoun at a clause start followed straight by an *-ing* verb or by *very*/*so*/*too* and an adjective (*He going home*, *She very busy*), leaving *being* and *having* alone (*It being late, we left*).
`missing-to` flags *go* + *the* + a common place (*go the park*) and *explain*/*describe* + an object pronoun + a clause or noun phrase (*explained me how*).
`subject-verb-basic` no longer reads *She very busy* as *he go* (it suggested *busies*).
Why: both are frequent learner errors, and the frames are narrow enough to keep correct text clean: questions invert the pronoun (*Is he going?*), and only listed places and pronouns are checked (*go the distance*, *explain the rules*).
Docs: rule-catalog.md (on by default).

## 2026-12-26: Six new confusable rules, `ing-ed-adjective`, and where each stops

Decision: new default-on, fixable rules `lay-lie`, `breath-breathe`, `quite-quiet`, `were-where`, `advice-advise`, `worse-worst`, and `ing-ed-adjective`.
Each fires only in a frame where the wrong word is almost never right: `lay-lie` only after *to*, a modal, or at the start of a command, because *lay* is also the past of *lie* (*I lay down for a nap*); `ing-ed-adjective` only with *I* or *we* and a preposition, because *I am boring* can be meant.
`lay-lie` also flags *laying* + *on*/*in* + a noun phrase (*was laying in bed*), so *The hens were laying in the barn* is a known false positive: the error is far more common than the intransitive egg-laying reading.
`verb-form` now flags *to* + *-ing* after *going* or *want* (*going to buying*), but not after *used*, since *used to working* is right; and *suggested to* + a verb only outside the passive (*It is suggested to restart* is common in instructions).
`missing-to` flags *want*/*need* + a listed plain verb, without *be*, since modal *need* takes it (*no special care need be taken*).
A capital *A* after a lowercase word is the letter, so *an A on the test* is clean and *a A* is `a-an`'s, not `repeated-word`'s.
*evidences* stays a known miss: it's also a verb, so it can't go in `irregular-forms`.
This refines the 2026-12-20 entry "Common errors win over rare correct readings in confusable rules".
*These kind of things* stays clean, as that entry says.
Why: auto-fix round 4 found these among the most common misses, and a before/after run on 78,000 words of READMEs and license text added one false positive (fixed: *need be*) and removed four (*an* before a letter).
Docs: rule-catalog.md (on by default).

## 2026-12-26: Narrower frames for verbs that are also nouns, and `will-in-time-clause`

Decision: agreement rules accept a verb that's also a noun when the frame rules out a compound noun: after a person noun such as *sister* or *boss* before a preposition or object (*My sister work at*), and after *everyone in …* before an object (*Everybody in my family love pizza*).
Before the verb in the prepositional-phrase variants of `noun-verb-agreement`, the optional adverb can't be a preposition, so *My sister works at the hospital on weekends* no longer reads *on* as an adverb and *weekends* as the verb.
In `subject-pronoun-object`, the guard for a clause after the pronoun (*for he is*) skips only true adverbs, so *gave Maria and I extra credit* is checked: *extra* is also an adjective.
New default-on rule `will-in-time-clause` flags *will* after *when*, *after*, *before*, *until*, or *once* only when the main clause already has *will* (*I will call you when I will get home*); not after *know*, *tell*, *ask*, and the like, where *when* starts an indirect question (*I'll tell you when he will arrive*), not after a noun (*the day when I will retire*), and not before *be*, which has no regular present to suggest.
`to-too` reads a sentence-final *to* after an object pronoun as *too* (*with you to.*), but not after *it* or before a question mark (*Who did you give it to?*).
`supposed-to` reads *I/we/they/you use to* + a verb at a clause start as *used to*, but not after *what* or *that* (*what I use to clean it*).
*I been waiting* stays a known miss: *They been there before* is a `good` example of `verb-form`, as a dialect form.
*A group of tourists were* is left alone as notional agreement.
This refines the 2026-12-20 entry "Common errors win over rare correct readings in confusable rules" and today's entry on six new confusable rules.
Why: auto-fix round 5 found these among the most common misses, and the same 78,000-word before/after run showed no new diagnostics.
Docs: rule-catalog.md (on by default).

## 2026-12-26: Question phrases, "lots of", and a comparative before a time word

Decision: `subject-verb-basic` checks number after a two-word question phrase (*How long have she lived here?*), after *what* and *who* as well as *where* and *why* (*What was they doing?*), after a question word + *is* + a plural noun (*Why is the kids still awake?*, *Where is the keys?*), and after *what*/*how* inside a sentence (*what time it start*).
*The police is* and *The people is* are checked there, because `noun-verb-agreement` leaves *police* alone everywhere as a plural-looking word.
`there-is-are` checks *lots of*, *plenty of*, and the like before a plural noun (*There is lots of reasons*); *There is lots of time* stays clean because the noun must be plural.
This refines the 2026-12-20 entry "There's a lot of + a plural", whose antipattern kept *lots* out of every variant.
`then-than` flags a comparative, a time word, and *then* before a noun or adverb (*warmer today then yesterday*); with the new comparative readings, *It was warmer then* is flagged as before for *more expensive then*, per the 2026-12-20 entry "Common errors win over rare correct readings".
`verb-form` flags *must*, *should*, *would*, *could*, or *might* + a past form, offering both the plain verb and *have* + the participle (*must finished*); *will*, *may*, and *can* are left out because they're also nouns (*his will stated*).
*The bus leave at seven* stays a known miss: a noun that isn't a person + a verb that's also a noun can be a compound (*the bus stop at the corner*).
Why: auto-fix round 6 found these among the most common misses.
Docs: rule-catalog.md (on by default).

## 2026-12-27: Fixable means safe on common correct text

Decision: a review of auto-fix rounds 4–6 found that their rules were tuned only against corrected versions of their own errors, so several fired on common correct English; each is narrowed rather than turned off.
The `laying` variant of `lay-lie` is no longer fixable: *The hens were laying in the barn* stays a known false positive, as the round-4 entry says, but `--write` no longer rewrites it, per [rule-catalog.md § Adding](../rule-catalog.md#adding-to-this-catalog).
`ing-ed-adjective` drops *worrying* and *tiring*, which are progressive verbs (*I was worrying about you*, *I'm tiring of his excuses*).
`to-too` reads a sentence-final *to* as *too* only after *with*, *love*, *miss*, or *thank* + a pronoun, because a stranded preposition is common (*the friend I wanted to introduce you to.*).
`your-youre` drops *see* and *like*, and the *they're* object variant drops *see*, *like*, and *find*, because they take a clause (*I see you're friends with Bob*, *You'll find they're experts*); *see you're new house* is a known miss again.
`noun-verb-agreement` drops *friend*, *doctor*, *coach*, and *child* from its person nouns, since they start compounds (*friend request*, *child support*), and lists compound heads for the rest (*father figure*, *manager review*); this refines yesterday's entry on verbs that are also nouns.
Smaller exceptions: *for the worse* in `worse-worst`, an elliptical modal (*what I could to help*) in `verb-form`, *has* as a main verb (*Who has the keys?*) in `subject-verb-basic`, object *her* in `advice-advise`, *attention to breath* in `breath-breathe`, *lay in a supply* in `lay-lie`, *quite, quite* in `quite-quiet`, and *you guys* in `your-youre`.
Why: a fixable rule must be safe to apply without a human looking, and a false positive on everyday text costs more than the miss it trades for.
Docs: rule-catalog.md.
