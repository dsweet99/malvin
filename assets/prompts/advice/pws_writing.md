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
- **Speak the Language**: Consult comparable writing (publicly available and/or local) from the same genre, field, time, social group, etc. to understand the appropriate lexicon. Use it.
- **Just-so story**: You observe an effect, invent a plausible mechanism that would produce it, then present that mechanism as an explanation. Distinguish between mechanisms you've established and mechanisms you've hypothesized. [kpop is your friend here, too.]
    Example: Bad: "RAASP improved performance because it reduced the number of irrelevant dimensions perturbed." Good: "RAASP improved performance. We suspect that it did so by reducing the number of irrelevant dimensions perturbed."
    Test: What else would the proposed mechanism predict? Have you checked?
- **Repetition masquerading as elaboration**: You make a claim, then follow it with a sentence that appears to explain or substantiate the claim but merely restates it.
    Example: Bad: "The estimator is sensitive to outliers. Extreme observations can substantially affect its estimates." Good: "The estimator is sensitive to outliers. Doubling the largest observation in our sample increased the estimate by 37%."
    Test: What does the reader know after reading the second sentence that they didn't know after reading the first?
- **Creeping generalization**: You conclude a paragraph or section with a statement that's broader than the evidence you've presented. The reader may take the statement for a summary and overlook the additional claim.
    Example: Bad: "ENN outperformed the GP on all six benchmark problems. Nearest-neighbor models are therefore preferable to GPs for Bayesian optimization." Good: Omit the second sentence.
    Test: Move the last sentence to the beginning of the paragraph. Does the rest of the paragraph substantiate it?
- **Phantom statistics**: You use words like "usually", "typically", "rarely", and "most" to soften a claim, inadvertently making an empirical claim about a distribution.
    Example: Bad: "Bayesian optimization typically requires hundreds of observations to converge." Good: "On five of our six benchmark problems, Bayesian optimization required at least 200 observations to reach the target."
    Test: What's the population? What's the denominator? Where'd you get the estimate?
- **Metaphor in lieu of explanation**: You use a metaphor to describe the relationship between two things, leaving the reader to figure out what the relationship actually is.
    Example: Bad: "There's a tension between recall and query latency." Good: "Searching more leaves of the tree improves recall but takes more time."
    Test: Replace the metaphor with a literal description of the relationship. If you can't, perhaps you don't understand the relationship yourself.
- **False range**: You mention two endpoints in a way that suggests you've covered the territory between them.
    Example: Bad: "We tested the algorithm on problems ranging from 10 to 1,000 dimensions." (when you tested only those two dimensionalities). Good: "We tested the algorithm on problems with 10 and 1,000 dimensions."
- **Compulsive symmetry**: You invent content to complete a parallel structure. This is a generalization of the reflexive rule of three. It's particularly tempting when writing tables, comparisons, and lists of advantages and disadvantages. It's OK to leave a table cell empty, to say "unknown", or to give one alternative more advantages than another.
    Example: You have two disadvantages to report for algorithm A and only one for algorithm B, so you dream up a second disadvantage for B.
- **Definition by etymology**: You infer the meaning of a technical term from the ordinary meanings of its constituent words. Look up the definition.
    Example: Bad: "A stationary Gaussian process is one whose predictions don't change as new observations arrive." Good: "A Gaussian process is stationary if translating all of its inputs by the same amount leaves their joint output distribution unchanged."
- **Uninformative example**: You construct an example that illustrates a definition but does little to improve the reader's understanding of it. When possible, choose an example that distinguishes the intended interpretation from a plausible misinterpretation.
    Example: Bad: "The median of 1, 2, and 3 is 2." (So is the mean.) Good: "The median of 1, 2, and 99 is 2. Increasing 99 to a million leaves the median unchanged."
    Test: What might the reader misunderstand before seeing the example that they'd understand afterward?
- **Forced analogy**: You explain something by analogy to something familiar, but the analogy breaks down precisely where the reader needs help understanding the unfamiliar thing.
    Test: Identify the correspondences between the two things and where the analogy breaks down. Does the analogy preserve the distinction you're trying to explain?
- **Compulsive compromise**: You're asked to choose between two alternatives. You recommend a combination of the two without establishing that the combination is preferable to either.
    Example: Bad: "A hybrid of GP and ENN would combine the strengths of both approaches." Good: "Use ENN. Fitting the GP alone would exhaust our computational budget."
    Test: What disadvantages does the proposed combination inherit from each alternative? What new disadvantages does it introduce?
- **Redundant conclusion**: You tell the reader what you're going to say, say it, then tell them what you've just said. Unless the reader needs a recap, use the conclusion to draw a conclusion.
    Test: Compare the introduction to the conclusion. If they say essentially the same thing, consider dropping one of them.
- **Phantom verification**: You claim to have verified something without having performed a check sufficient to establish the claim.
    Example: Bad: "All edge cases have been handled." Good: "The implementation passed tests for empty inputs, duplicate observations, and zero variance."
    Test: Identify the check you actually performed, its result, and what that result establishes.
- **Premature commitment**: You choose a grammatical or rhetorical structure that commits you to supplying information you haven't established. You then invent, exaggerate, or repeat information to complete the structure.
    Examples: "There are three reasons why ...", "Although X has several advantages ...", "This phenomenon occurs because ...", "The implications extend beyond ...", "Perhaps the most important lesson is ...".
    Establish what you have to say before choosing a structure in which to say it. When editing, feel free to abandon the structure.
- **Is it better, though?**: Stating merely that something has changed when the reader is interested in whether something is better or worse. The ambiguity frustrates the reader. Be explict.
    Example: Bad: Version B moves the metric from A's value.  Good: Version B is better.
- **Oxford Comma:** Use Oxford commas.

