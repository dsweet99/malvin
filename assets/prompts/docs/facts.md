# Facts (experimental, developer-only)

This file is a developer reference. It is not embedded in `malvin --doc`, and the facts
commands are hidden from `--help`, because the facts system is off by default.

## Enabling

Add this to `~/.malvinconf/config.toml` by hand (malvin never writes it):

```toml
[experimental]
facts = true
```

A missing `[experimental]` table or `facts` key means off. A value that is not a boolean logs a
warning and also means off. With the flag off:

- `header.md` renders `{{ facts_insert }}` as empty, so agents are not told about `malvin --facts`.
  With the flag on, it renders `assets/prompts/facts_header.md`.
- The background fact agent (`new_fact.md` / `tidy_facts.md`) never starts.
- `malvin --facts` and `malvin admin facts add|remove` exit 1 with `the facts feature is not enabled`.

The flag is read through `malvin::config::malvin_config_file::facts_enabled()`
(`[experimental]` parsing lives in `src/config/experimental_config.rs`).

## Background fact agent

Run artifacts `fact_agent_prompt.md`, `fact_agent.log`, `fact/trace.jsonl`: the background fact
agent (started when a task runs past 5 minutes, at most once an hour; `new_fact.md` or
`tidy_facts.md`, 50/50) writes its prompt, its stderr and final reply, and its own audit trace,
kept apart from the lite summarizer's `lite/trace.jsonl`. Like the request summary worker, it is
not counted toward the agent's memory limit.

## Usage

```text
malvin --facts [TAG]
malvin admin facts add FIELD=VALUE...
malvin admin facts remove FACT_ID
```

### `--facts`

Print saved facts from `~/.malvinconf/facts.jsonl`, or list them when `TAG` is omitted. Does not spawn an agent or create a run directory. It shares its list and body printing code with `--advice`, so the two look alike.

- `malvin --facts` — prints how to open a full fact (`malvin --facts TAG`), a `TAG: Description` heading line, then one `<fact_id>: <description>` line per fact. Descriptions are cut to at most 7 words (the same `MAX_DESC_WORDS` constant, in `src/desc_limit.rs`, that bounds advice descriptions).
- `malvin --facts TAG` — prints the fact whose `fact_id` is `TAG`: its description, the fact text, then its symptoms. An unknown TAG exits 1 and lists the known ids.
- A missing, empty, or blank-only file is not an error: the list prints `No facts saved yet.` Lines that are not valid JSON objects with `fact_id` and `fact` strings are skipped. A file that exists but cannot be read exits 1 with an error naming the path.
- A fact without a `description` field shows its first 7 words. `malvin admin facts add` stores `description=...` (at most 7 words) when given, otherwise the first 7 words of the fact.
- `malvin admin facts add` and `malvin admin facts remove` hold `facts.jsonl.lock`, write the whole new file to `facts.jsonl.tmp`, sync it, and rename it over `facts.jsonl`, so an interrupted command never leaves a half-written file.

### `facts add`

`malvin admin facts add field_name=value [field_name=value ...]` appends one fact to `~/.malvinconf/facts.jsonl` and exits (no agent, no run logs). It is meant for LLM agents: fields may come in any order, and bad input is rejected with an error and exit status 1.

- Fields: `fact_id` (required; lowercase letters, digits, `-`, `_`; starts with a letter; at most 64 characters; must not already exist in the file), `description` (optional; at most 7 words; defaults to the first 7 words of `fact`), `fact` (required; at most 4000 characters), and `symptoms` (optional; repeat the field once per symptom; at most 20, each at most 500 characters).
- Values are trimmed, must be non-empty, and must be a single line without control or invisible formatting characters. Unknown or repeated `fact_id`/`fact` fields are errors. Quote values that contain spaces.
- The file and its directory are created if missing. A lock file `facts.jsonl.lock` guards the uniqueness check; remove it if a crashed run left it behind.
- Example: `malvin admin facts add fact_id=tectonic-path fact="Only Tectonic is installed." symptoms="pdflatex not found"`

### `facts remove`

`malvin admin facts remove FACT_ID` deletes the fact with that `fact_id` from `~/.malvinconf/facts.jsonl` and exits. An unknown id, an invalid id, or a missing file is an error with exit status 1. Other lines are left untouched. The same `facts.jsonl.lock` lock guards the rewrite.
