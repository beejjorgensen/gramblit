# Built-in Rule Catalog (v1 starter set)

These rules ship in `data/en/rules/*.toml`.
Every one can be tuned (see [config.md](config.md)).
"Default" means its state in the `default` profile.
The `strict` profile turns on everything in `style` and `typography` as well.

The examples here are only illustrations.
The rule files hold the authoritative examples, which `--test-rules` runs.

## On by default

| id | Category | Severity | Fixable | Matcher | Example → suggestion |
|---|---|---|---|---|---|
| `a-an` | grammar | error | yes | variants | *a apple* → *an apple*; *an university* → *a university*; *a hour* → *an hour*; *an UX designer* → *a*; *a A on the test* → *an* |
| `repeated-word` | typo | error | yes | pattern (`same_as`) | *the the* → *the* |
| `could-of` | grammar | error | yes | phrases | *could of* → *could have* |
| `its-its` | usage | error | no | variants | *its raining*, *its gone*, *Its time to*, *Its getting late* → *it's*; *it's tail*, *all of it's leaves*, *raised it's prices* → *its* |
| `your-youre` | usage | error | no | variants | *your welcome*, *your done*, *Your late.*, *I think your right*, *If your tired,*, *I hope your back soon*, *sure your okay* → *you're*; *Thanks for you help* → *your*; *You're car is*, *find you're keys*, *Thanks for you're help*, *see you're new house*, *Is this you're coat?*, *Is that you're dog?* → *Your* |
| `their-there-theyre` | usage | error | no | variants | *their is*, *over their.*, *over their by the fence* → *there*; *there car*, *left there backpacks*, *sold they're house*, *left they're toys* → *their*; *There going*, *I think there coming*, *Their coming over* → *They're* |
| `then-than` | usage | error | no | variants | *bigger then*, *more expensive then*, *warmer today then yesterday* → *than*; *and than went*, *the park, than we got* → *then* |
| `less-fewer` | usage | info | yes | pattern | *less friends* → *fewer friends* |
| `whose-whos` | usage | error | yes | variants | *who's book*, *know who's phone this is* → *whose*; *whose going*, *Whose ready?* → *who's* |
| `to-too` | usage | error | yes | variants | *is to tall* → *too*; *went too the store* → *to*; *have to many*, *spent to much money*, *Me to!*, *with you to.* → *too* |
| `supposed-to` | usage | error | yes | variants | *was suppose to* → *supposed*; *not use to it*, *We use to go* → *used* |
| `double-negative` | usage | warning | no | variants | *don't have no money* → *any*; *can't hardly* (no suggestion) |
| `irregardless` | usage | warning | yes | phrases | *irregardless* → *regardless* |
| `despite-of` | usage | warning | yes | phrases | *despite of* → *despite*; *inspite of* → *in spite of* |
| `compound-verb` | usage | warning | no | variants | *will payoff* → *pay off*; *to setup the server* → *set up* |
| `apostrophe-plural` | usage | warning | no | variants | *three apple's*, *The boy's are playing* (no suggestion) |
| `alot` | typo | error | yes | phrases | *alot* → *a lot* |
| `lose-loose` | usage | warning | no | variants | *loose the game*, *Don't loose hope*, *loose track of* → *lose*; *My belt is lose* → *loose* |
| `lets-lets` | usage | error | yes | pattern (`sentence_start`) | *Lets go* → *Let's* |
| `affect-effect` | usage | warning | no | variants | *the affect of* → *effect*; *will effect everyone*, *will effect small businesses*, *How will this effect my grade?*, *didn't effect me*, *seem to effect him* → *affect* |
| `weather-whether` | usage | error | yes | patterns | *weather or not*, *know weather to*, *not sure weather he's* → *whether* |
| `discuss-about` | usage | warning | yes | phrases | *discussed about* → *discussed* |
| `lay-lie` | usage | warning | yes | variants | *need to lay down for a while*, *Lay down on the bed*, *likes to lay in the sun* → *lie*; *was laying on the couch* → *lying* |
| `breath-breathe` | usage | error | yes | patterns | *I can't breath*, *Breath in* → *breathe* |
| `quite-quiet` | usage | warning | yes | patterns | *Please be quite.*, *Keep quite about it*, *be quite in the library* → *quiet* |
| `were-where` | usage | error | yes | patterns | *I don't know were I put it*, *Were are you going?*, *That's were we met* → *where* |
| `advice-advise` | usage | error | yes | variants | *I advice you to rest* → *advise*; *some good advise* → *advice* |
| `worse-worst` | usage | warning | yes | patterns | *the worse day of my life*, *worse case scenario* → *worst* |
| `subject-verb-basic` | grammar | error | no | variants | *he go* → *goes*; *they goes* → *go*; *I is* → *I am*; *he don't* → *doesn't*; *Is they* → *Are*; *Why do he*, *Do your sister still work*, *How much do this jacket cost* → *does*; *What does your parents think*, *Is your parents coming*, *Why is the kids* → *do*, *Are*, *are*; *How long have she*, *What was they* → *has*, *were*; *The police is* → *are*; *what time it start* → *starts*; *I hope you has* → *have*; *She were late* → *was* |
| `noun-verb-agreement` | grammar | warning | no | variants | *The dogs runs*, *My neighbor's kids plays* → *run*, *play*; *The dog go*, *Our dog always bark* → *goes*, *barks*; *Everyone have*, *Everyone on the team agree*, *Everybody in my family love*, *Who want* → *has*, *agrees*, *loves*, *wants*; *My sister work at*, *The baby cry every time* → *works*, *cries*; *One of the dogs are*, *Every one of these apples are*, *Everyone of us have* → *is*, *has*; *Learning a language are* → *is*; *The list of items are*, *The house on the hill with the big windows need* → *is*, *needs*; *The cookies she baked was* → *were*; *The manager, together with two assistants, are* → *is*; *the instructions on the back of the box doesn't* → *don't*; *My brother, who lives in Seattle, come* → *comes*; *The man who live* → *lives*; *The news are* → *is*; *Arrays decays* → *decay*; *A lot of time were* → *was*; *Neither the teacher nor the students was* → *were* |
| `determiner-noun-agreement` | grammar | warning | no | variants | *this apples* → *apple*; *these apple*, *two dog* → *apples*, *dogs*; *much friends* → *many*; *a thousand peoples* → *people*; *one of my friend*, *many of my friend* → *friends*; *an advice*, *a good news* → *some*; *many money* → *much*; *these information* → *this* |
| `if-would-have` | grammar | warning | yes | patterns | *If I would have known* → *had* |
| `noun-and-verb` | grammar | warning | no | patterns (`clause_start`) | *The dog and went shopping* (no suggestion) |
| `missing-be` | grammar | warning | yes | variants (`clause_start`) | *He going home* → *He is*; *She very busy* → *She is* |
| `missing-to` | grammar | warning | yes | variants | *go the park* → *to the*; *explained me how*, *talk you about* → *to me*, *to you*; *want go* → *want to go*; *listens music* → *listens to music* |
| `ing-ed-adjective` | grammar | warning | yes | variants | *I am very exciting about*, *I'm interesting in* → *excited*, *interested* |
| `will-in-time-clause` | grammar | warning | yes | variants | *I will call you when I will get home* → *when I get* |
| `resumptive-pronoun` | grammar | warning | yes | pattern (`sentence_end`) | *dinner, which it was delicious* → drop *it* |
| `verb-form` | grammar | error | no | variants | *has went* → *gone*; *can goes* → *go*; *didn't went* → *go*; *could been* → *could have been*; *I seen* → *saw*; *Has he ate* → *eaten*; *Can you helps*, *Can you sent* → *help*, *send*; *can't believed*, *have to returned* → *believe*, *return*; *I am agree* → *I agree*; *Why does the loop runs* → *run*; *must to finish* → *must finish*; *looking forward to see*, *enjoys to read* → *seeing*, *reading*; *going to buying*, *used to played* → *buy*, *play*; *must finished* → *must finish*; *Who did you went* → *go* |
| `double-comparative` | grammar | warning | yes | variants | *more taller* → *taller*; *most smartest* → *smartest*; *the most easiest way* → *the easiest way* |
| `irregular-forms` | grammar | error | partly | phrases (generated) | *catched* → *caught*; *runned* → *ran*/*run*; *childs* → *children* |
| `there-is-are` | grammar | warning | no | variants | *There is many people*, *There has been many changes*, *There isn't any eggs*, *There is lots of reasons* → *are*, *have*, *aren't*, *are*; *There are a problem* → *is*; *There's three*, *There's a lot of reasons* → *There are*; *Here's the papers* → *Here are* |
| `compound-subject-verb` | grammar | warning | no | variants | *the cat and the dog is* → *are*; *my brother and I goes* → *go* |
| `object-pronoun-subject` | grammar | error | yes | variants | *Her went* → *She went*; *Me and my brother went* → *My brother and I went*; *Me and him went* → *He and I went*; *Us students need* → *We*; *Myself and John will* → *John and I will* |
| `subject-pronoun-object` | grammar | error | no | variants | *to he* → *to him*; *between you and I* → *between you and me*; *invited my wife and I*, *call my husband or I*, *gave Tom and I a raise*, *gave Maria and I extra credit* → *me* |
| `who-whom` | grammar | warning | yes | pattern | *the man whom lives here* → *who* |
| `sentence-capital` | punctuation | warning | yes | pattern (`sentence_start`) | *the end. then…* → *Then* |
| `unclosed-relative-clause` | punctuation | warning | no | pattern | *The talk, which was held in May was busy* → *May,* |
| `double-space` | typography | info | yes | regex | two spaces between words → one |
| `space-before-punct` | punctuation | warning | yes | regex | *Hello , world* → *Hello, world* |
| `missing-space-after-punct` | punctuation | warning | yes | regex | *one,two* → *one, two* (not inside numbers or URLs) |
| `spelling` | typo | error | no | builtin | see [spelling.md](spelling.md) |

## Off by default (turned on by `strict`)

| id | Category | Severity | Params | Matcher | Flags |
|---|---|---|---|---|---|
| `passive-voice` | style | info | — | pattern | *was thrown*, *is being considered* |
| `long-sentence` | style | info | `max_words = 35` | builtin `sentence-length` | Sentences longer than `max_words` |
| `wordiness` | style | info | — | phrases | *in order to* → *to*, *at this point in time* → *now* |
| `weasel-words` | style | info | — | phrases | *very*, *quite*, *fairly*, *somewhat* (no suggestion) |
| `cliches` | style | info | — | phrases | *at the end of the day*, *low-hanging fruit* |
| `adverb-overuse` | style | info | — | pattern (`pos = "RB"`, `-ly`) | *really quickly ran* |
| `could-care-less` | style | info | — | phrases | *could care less* → *couldn't care less* |
| `dangling-modifier` | style | warning | — | pattern | *Running down the hall, the room was found by the manager* |
| `comma-splice` | style | warning | — | pattern | *The keynote was the best part, it was fun* → *;* |
| `smart-quotes` | typography | info | — | regex | `"quoted"` → `“quoted”` |
| `missing-final-period` | typography | info | — | regex | A paragraph of two or more sentences ending *…was delicious* → *.* |
| `oxford-comma` | punctuation | info | `prefer = "always"` | builtin `oxford-comma` | *red, white and blue* → *red, white, and blue* |

## Worked examples

`a-an` is the worked example for `[[rule.variant]]` in [rules.md](rules.md#variants).
Two more:

```toml
[[rule]]
id = "repeated-word"
category = "typo"
severity = "error"
fixable = true
message = "Repeated word \"{1}\"."
pattern = [ { regex = "[\\w'-]+" }, { same_as = 1, mark = true } ]
suggest = [""]
antipatterns = [
  [ { word = "that" }, { word = "that" } ],
  [ { word = "had" }, { word = "had" } ],
]
examples = [
  { bad = "It was the the best.", fix = "It was the best." },
  { good = "He said that that was fine." },
]
```

The marked span is the second word.
The suggestion `""` deletes it along with the space before it (see [deletions in pattern rules](rule-patterns.md#suggestions-and-messages)).

```toml
[[rule]]
id = "subject-verb-basic"
category = "grammar"
severity = "error"
message = "\"{2}\" doesn't agree with \"{1}\"."

[[rule.variant]]
pattern = [ { words = ["he", "she", "it"] }, { word = "don't", mark = true } ]
suggest = ["doesn't"]
examples = [ { bad = "He don't care.", fix = "He doesn't care." }, { good = "They don't care." } ]

[[rule.variant]]
pattern = [ { words = ["they", "we", "you"] }, { word = "was", mark = true } ]
suggest = ["were"]
examples = [ { bad = "They was late.", fix = "They were late." }, { good = "It was late." } ]
```

## Adding to this catalog

A new bundled rule needs:

* a unique id
* `bad` and `good` examples
* a row in this file
* a decision on whether it's on by default

Lean toward default-off for anything with noticeable false positives.
Fixable rules have to be safe enough to apply without a human looking.
When in doubt, mark them non-fixable.
