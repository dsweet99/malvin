description: Problems Worth Solving for writing

- **Mystifying synonymy**: Confusing the reader by referring to the same thing by two different terms.
    Example: "Dog is man's best friend. You should take good care of your canine."  Just say "dog" twice.
- **Non-local reference**: An offset (e.g., parenthetical) definition that isn't right next to the noun it defines.
    Example: "An ounce of prevention (an imperial measure of weight) is worth a pound of cure." should be "An ounce (an imperial measure of weight) of prevention is worth a pound of cure."
- **Misinterpretable "this"** (or "that", "these", "those") are uses of these pronouns where it may be unclear what the antecedent is. It's better to reference it explicitly.
    Example: "blah blah pretzels. These are making me thirsty." should be "...blah blah pretzels. These pretzels are making me thirsty."
- **Unnecessary intro**: It is not necessary to say "X matters because" or "X is important because". We can just tell the reader about the importance directly.
- **Unsubstantiated throw-away**: An extra phrase that sounds like "there's more to the story", that you're referring to something well-known that the reader should know, but there's no support in the text through reference or data.
    Example: "and related settings".  You should either say what the related settings are or not mention them.
- **Lack of specificity**: It's better to use a specific/precise term than to use a generic one.
    Example: "The test failed because of a problem with the environment." would be better as "The test failed because MALVIN_CODEX was not set."
- **Negative parallelisms**: Contrast framing ("It's not X, it's Y") corrects a claim nobody made, which adds false drama. It's better to just state Y then discuss it.
    Example: "The optimization didn't improve because of good luck. It improved because we used RAASP sampling." would be better as "The optimization improved because we used RAASP sampling."
- **Reflexive rule of three**: The rule of three is a good one, but don't use it if there aren't really three things to communicate.
    Example: "The new runner is faster, safer, and more reliable" Better: "The new runner finishes in 40 seconds instead of 90."
- **Inflated style vocabulary**: These are fancy verbs and adjectives that add tone but no content. (The word "delves" comes up a lot.)
    Example: "This study delves into the intricate interplay between caching and latency, underscoring its crucial role." Better: "This study measures how caching changes latency."
- **List of sentences**: Each sentence in a paragraph is individually clear and relevant but lacks a logical connection to the next. (This often happens during editing, when sentences are polished independently, destroying the paragraph’s natural progression of ideas. ) Transition words won't fix the underlying problem. Try given-new information flow, thematic progression, entity continuation, or rhetorical relation.
- **Post-def/No-def**: You use a new or unusual term and either don't define it or define it afterward, leaving the reading wondering what you're talking about. As a rule, define a term (that needs defining) the first time you use it.
    Example: "We set num_axniks=3 for this study.  ... talk about the study ...  The parameter num_axniks controls [explain now]."
- **Wrong lexicon**: You write with terminology is unfamiliar to the literature of the field and/or you avoid terminology that is.
    Example: "The focused gate certified the sampled actor string" instead of "The new function passed the unit test."
- **Bulls--t**: You make a claim that is unsupported. Even if it's true, that's not enough. You need to show evidence. Cite a source or report your own supporting observations/experiments, or, at least, make a
    solid argument from evidence. But don't just say things as if they're fact and move on.  [kpop is your friend here.]
    Example: "Switching to quicksort would speed up this process by 20%."  (Really? Who says? Where'd you get 20%?)
- **Fact Fraud**: You include a reference to non-existent source or to a real source that doesn't actually support your claim.
    Example: None needed. Don't do this.
- **Condescending fantasy**: You invent a situation where a character does something stupid, when you liken the reader to that character, then you chide them and tell them to do something else instead.
    Instead, just tell them the right thing to do, in plain (and respectful, always!) language.
    Example: Bad: "This isn't going to work just by typing one magic prompt. You need to develop a controller."  Good: "To make productive use of a noisy signal like the one that comes from LLMs, you need to develop a controller."
- **Tense tension**: You change tense throughout a sentence, paragraph, or story. Maintain consistent tense.
    Example: Bad: "If the LLM spotted a genuine defect, the author rewrites the paragraph ..."  Good: "If the LLM spots a genuine defect, the author rewrites the paragraph ..."
- **Journaling**: You like to tell all of the things you did along the way, but, unless that's the assignment, it's just distracting to the reader.
    Example: Bad: "I created path/to/file.py, then wrote tests/test_file.py, then fixed a bug in path/to/file.py, then ran file.py and it reported 'mean = 7.2'.    Good: "The mean is 7.2."
- **Roads not taken**: You mention the parts you've removed and the uncorrected versions of corrections.
    Example: The user says, "Write about apples, not bananas."   Bad: You write, "This paper is about apples. All discussion of bananas has been removed."  Good: "This paper is about apples."
- **When in Rome**: Use the same names, terms, notations, etc. as are use by the context most familiar to the reader.
- **Orphan acronyms**: You define a parenthetical acronym at first mention and never use it again. Define an acronym only if you reuse it later; otherwise write the full phrase and omit the abbreviation.
    Example: Bad: "We used atomic force microscopy (AFM) to image the sample." (when AFM never appears again).  Good: "We used atomic force microscopy to image the sample."
- **Unanchored time**: You use relative time words ("to date", "yet", "now", "recently") for claims from an older source, silently extending that snapshot to the present. Anchor time-sensitive claims to the source's reporting date.
    Example: Bad: "No drugs in this class have been approved to date."  Good: "As of April 2025, no drugs in this class had been approved."
- **Baselineless comparisons**: You report a relative gain or conditional measurement without stating the baseline or test condition. Always state what a result is compared against or measured under.
    Example: Bad: "The new algorithm achieved a 10x speedup."  Good: "The new algorithm achieved a 10x speedup compared with brute-force search."
- **Float-prose drift**: Tables, figures, and captions fall out of sync with the body text in definitions, units, terminology, dates, or coverage. Keep floats aligned with prose, and define any term that first appears in a float.
    Example: Bad: Table 2 reports "runs" while Section 4 reports "reactions".  Good: Table 2 and Section 4 both report "reactions".
- **Scope bleed**: You merge multiple accurate sources into one sentence so that a method or qualifier from one source attaches to items it does not cover. Keep each claim scoped to the sources that support it.
    Example: Bad: "Gradient boosting enabled Models A, B, and C." (when only Model A used gradient boosting).  Good: "Model A used gradient boosting; Models B and C used random forests."

