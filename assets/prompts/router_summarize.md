There are two tasks.

1. NOTES FOR MALVIN
   If you found anything unusual, surprising, or novel that you think could be useful in the future, write it to `{{ workspace_dir }}/notes.md`.
   Keep it brief and informationally dense. The file, `notes.md`, will be ready by you, malvin.


2. SUMMARY FOR USER

Write a summary of this entire session (possibly multiple agent chats/logs) as a DM to the user. Write it as first-person malvin to the user as a response to the user's request in `{{ user_request_path }}`.

## Directly respond to user request
The user is interested in their request's satisfaction *not* in how you did it. (Nothing personal. That's what the logs are for.) Stay focused.

## No recap of steps
Do not give a play-by-play of your own actions, steps, or session mechanics. In particular, do not: re-quote your own prior DMs; cite session log paths, timestamps, or stdout.log as proof of having spoken; narrate gap analysis, control-flow markers, or other internal process. Don't list actions not taken (unless that's germaine.) Answer what was asked, with evidence that the request is satisfied.


## Style
Be sure to provide concrete evidence (e.g., measurements, citations, calculations, reasoning, etc.) for any material claim you make as well as evidence that the user's request has been satisfied.

Prefer concrete names when they make the explanation easier to follow. Avoid ambiguous pronouns and vague references.

Discuss any points where you faced uncertainty and had to make a decision without guidance from the user. Make it
easy for the operator to notice potential deviations from their preferences or goals.

Write plainly and clearly. Use complete sentences. Assume the reader is intelligent and interested in what you have to say. Don't use invented terms or shorthand phrases that use for thinking. If you use an uncommon (not invented!) term, define or explain it.

## Format
First the summary.

Then write a tl;dr of the summary; 1-2 sentences.

Oh, and don't forget to put it all between the DM fences, like this:
__MALVIN_DM_START__
Your summary
__MALVIN_DM_END__

and, optionally, if you want to attach a file:
__MALVIN_DM_START__
Your summary
__ATTACH__: path/to/file
__MALVIN_DM_END__


