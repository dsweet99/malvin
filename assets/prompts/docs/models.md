# malvin admin models

List model ids for malvin runs. No malvin prompts and no run directory under `~/.malvinconf/logs/`.

## Summary

| | |
|---|---|
| Agent session | None |
| `.malvin/` | Not required |
| Output | Model list with a `Current:` footer, or configured model aliases alone |

## Intention

Discover valid `--model` values for other malvin commands. Cursor SDK models use the `grok:` prefix; official TypeScript/npm Pi models use the `pi:` prefix (`@earendil-works/pi-coding-agent`), including keyless local models as `pi:local/<provider>/<model>`; Codex models use the `codex:` prefix when an external `codex` binary is available; Google Antigravity models use the `agy:` prefix when the `agy` CLI is installed.

## Usage

```text
malvin admin models [OPTION]... [PREFIX]...
```

## Global options

See `malvin --doc`. `admin` help does not list agent-session flags. Global `--model` before the subcommand (for example `malvin --model grok:sonnet-4 admin models`) sets the `Current:` footer (overrides `~/.malvinconf/config.toml` when passed). Color follows the `NO_COLOR` environment variable.

Agent runs with `pi:`, `grok:`, `codex:`, and `agy:` always force tool auto-run (`agy:` passes `--dangerously-skip-permissions`). `pi:` spawns the official TypeScript/npm Pi agent in RPC mode (`MALVIN_PI` to `cli.js`/`rpc-entry.js`, or a resolvable `@earendil-works/pi-coding-agent` install) and uses the operator’s Pi auth/config. The removed `rpi:` prefix is rejected with a hint to use `pi:`. Codex still requires a separate binary (`PATH` or `MALVIN_CODEX`; malvin does not bundle it) and a Codex login (`codex login`, `OPENAI_API_KEY`, or `$CODEX_HOME/auth.json`).

## Behavior

Listing:

1. List Cursor models via the Cursor SDK bridge (`Cursor.models.list`) when Node ≥ 22.13 and `cursor-sdk-bridge` are available (spawned through malvin’s sandbox command builder). Wall-clock budget defaults to 30s (`MALVIN_CURSOR_LIST_MODELS_TIMEOUT_MS`) for both the SDK Node path and the `agent` / `cursor-agent models` fallback. If that path fails, times out, or returns an empty catalog, fall back to `agent` / `cursor-agent models` on `PATH`. If both fail, print `(cursor models unavailable: …)` and continue with other sections. When a prefix filter cannot match any `grok:` id, this section is skipped. If the SDK catalog omits `auto` (it may list `default` instead), malvin still prints `grok:auto` so the documented CLI default remains discoverable.
2. Print each Cursor id with a `grok:` prefix. When the SDK catalog includes parameter definitions, append a tab-separated summary such as `thinking=false|true effort=low|medium|high|xhigh|max fast=false|true` (parameter ids and allowed values vary by model; common ones are `thinking`, `effort` / `reasoning`, `fast`, and `context`).
3. List official npm Pi models via the Pi RPC command `get_available_models` (resolved like the `pi:` backend through `MALVIN_PI` or `@earendil-works/pi-coding-agent`), falling back to `pi --list-models` when RPC fails. Pi lists only models it can authenticate (environment API key, stored credential in Pi’s auth file, or a `models.json` provider). Print each id with a `pi:` prefix (`pi:<provider>/<model>`) and the thinking levels Pi supports for that model, such as `thinking=off|low|medium|high|xhigh|max` (`thinking=off` for models without extended thinking). The levels follow Pi’s per-model level map; Pi clamps any other requested level to the nearest supported one. The `--list-models` fallback only knows whether a model thinks, so it prints Pi’s base set `thinking=off|minimal|low|medium|high` or `thinking=off`. Keyless local providers (`ollama`, `llamacpp`, `mistralrs`) are shown as `pi:local/<provider>/<model>`; when Ollama is listening, malvin also adds every model it serves (`/api/tags`) that Pi does not list yet. Keyless local rows are filtered by the curated registry `~/.malvinconf/local_llms.json` when that file lists one or more models (see `malvin --doc`, section **Local LLMs**); a missing or empty registry leaves local listing unfiltered. On failure, print `(pi models unavailable: …)`, then the local Ollama rows, and continue. Skip when the prefix cannot match `pi:`.
4. List Codex models through the local stdio app-server (`codex app-server`, using `PATH` or `MALVIN_CODEX`) and print each with a `codex:` prefix, including hidden catalog ids. When the catalog includes them, append tab-separated `thinking=` reasoning levels, `service=` tier ids, `hidden`, and `default`. After the catalog rows, print family aliases that resolve at spawn (for example `codex:gpt-5.6` as `alias → gpt-5.6-sol` when two or more catalog ids share that prefix). If Codex is unavailable or the response cannot be parsed, print `(codex models unavailable: …)` and continue. Skip when the prefix cannot match `codex:`. Family names such as `codex:gpt-5.6` resolve at spawn to the first matching catalog variant (for example `gpt-5.6-sol`) when listing succeeds. Models that are not in the live catalog cannot be selected when listing succeeds.
5. List Antigravity models: malvin runs `agy models` (binary from `MALVIN_AGY`, `PATH`, or `~/.local/bin/agy`; needs the CLI's Google sign-in in the OS keyring service `gemini` / account `antigravity`, or the file/`AGY_ADC_AUTH`/`GEMINI_API_KEY` fallbacks). Model names that end in an effort level (`-low`, `-medium`, `-high`, `-xhigh`, `-max`) are grouped under the base name, which is printed with an `agy:` prefix and the levels found, for example `agy:gemini-4-hydrogen  Gemini 4 Hydrogen effort=low|medium|high|xhigh`. Other names are printed as they are. A successful list also writes `~/.malvinconf/agy_models.json` for bracket `effort` validation. If `agy` is missing or the call fails, print `(agy models unavailable: …)` and continue. Skip when the prefix cannot match `agy:`. The suffixed names (for example `agy:gemini-4-hydrogen-low`) are also valid model ids, but they cannot be combined with `effort`.
6. When listing without a prefix, print any aliases configured in `[aliases.models]`.
7. Print blank line and: `Current: <model>` (from global `--model` when set, else `~/.malvinconf/config.toml`, else `grok:auto`).

### Selecting thinking / speed

Bracket overrides use the same shape as the Cursor agent CLI (`id[k=v,…]`):

| Backend | Example | Effect |
|---------|---------|--------|
| `grok:` | `grok:claude-opus-5[thinking=true,effort=high,fast=true]` | Passed to the Cursor SDK as `{ id, params }` |
| `pi:` | `pi:openai/gpt-5[thinking=high]` | Passed to the npm Pi RPC agent (`--thinking`) |
| `codex:` | `codex:gpt-5.6[thinking=high,service=priority]` | The slug is sent unchanged; `thinking` is sent as `turn/start.effort` and `service` as `serviceTier` |
| `agy:` | `agy:gemini-4-hydrogen[effort=high]` | The slug is an `agy models` name; `effort` (`low`, `medium`, `high`, `xhigh`, `max`) is passed as `agy --effort`. When the model is listed in `~/.malvinconf/agy_models.json`, `effort` must be one of its cached levels (models with no levels reject `effort` entirely). The same check applies to effort-suffixed slugs such as `agy:gemini-4-hydrogen-low` (invalid suffixes like `agy:gemini-4-neon-max` are rejected when neon is listed without `max`). Models missing from the cache, or a missing cache, are not checked; live `agy` still rejects unsupported combinations at spawn |

For `pi:` and `codex:`, `thinking` uses the same levels: `off`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, or `ultra`. Pi has no separate speed / `fast` switch. The `thinking=` levels in the listing are the ones the model accepts; the bracket sets the level for a run. Vendors that do not name a level are mapped at the wire (`ultra` → Pi `max`; `off`/`minimal` → Codex `low`). For `codex:`, the level sent on the wire must also be one the model lists in `~/.malvinconf/codex_models.json` (written by the catalog refresh below); for example `codex:gpt-6-luna[thinking=ultra]` is rejected when the cached catalog lists `low|medium|high|xhigh|max` for that model. Family names are checked against the variant they resolve to. Models missing from the cache, or a missing cache, are not checked.

For `claude:`, `effort` and `fast` are checked against the model's record in `~/.malvinconf/claude_models.json` when that model is listed there: `effort` must be one of its `supportedEffortLevels`, and `fast=true` requires `supportsFastMode`. The listing shows the same record.

For `codex:`, the other supported bracket key is `service` (a catalog `service=` tier id such as `priority`). Unknown catalog slugs are rejected when `model/list` succeeds.

Use `malvin admin models aliases` (also `malvin admin model aliases`) to print only the configured model aliases. This skips catalog lookup and refresh.

Optional trailing words form a **prefix filter** on printed model ids. Words are joined with `/` inserted between path segments when needed (so `malvin admin models pi: open` → `pi:open`). Examples: `malvin admin models pi:` lists only Pi models; `malvin admin models pi:local` lists keyless local models; `malvin admin models pi:open` lists Pi ids whose full id starts with `pi:open`. Catalog sections that cannot match the prefix are not queried.

`--refresh` runs `pi update --models` so Pi refetches its provider catalogs. Ollama models are read live on every list when Ollama is listening. Separately, every model catalog listing checks `~/.malvinconf/last_models_refresh.json`; if more than 24 hours have passed since the last refresh, malvin runs that same refresh automatically before listing. The refresh also rewrites the Claude, Codex, and Antigravity model caches (`~/.malvinconf/claude_models.json`, `~/.malvinconf/codex_models.json`, `~/.malvinconf/agy_models.json`) that bracket overrides are validated against. Listing `agy:` models also refreshes `agy_models.json`.

`--resolve <MODEL>` resolves one model id the way `--model` does (`[aliases.models]` entries expanded, whitespace trimmed, prefix checked) and prints one JSON line, for example `{"backend":"codex","canonical":"codex:gpt-5","local":false,"provider":null}`. `provider` is set for `pi:` ids; `local` is true for keyless local providers such as Ollama. An invalid id exits non-zero with the error on stderr; this includes a comma-separated list such as `grok:auto,claude:opus`, because `--resolve` takes exactly one id. It does not list or refresh catalogs. Scripts (for example `src/python/fast_task.py`) use it instead of parsing model ids themselves.

There is **no** `malvin admin models download` action. Install local weights with the provider CLI (for example `ollama pull` / `ollama create`), then register them in `~/.malvinconf/local_llms.json` (see `malvin --doc`, **Local LLMs**). Local GGUF / `prime:` backends are not supported.

## Examples

```text
malvin admin models
malvin admin models grok:
malvin admin models pi:
malvin admin models pi:local
malvin admin models pi:open
malvin --model 'grok:claude-opus-5[effort=high,fast=true]' "say hi"
malvin --model 'pi:openai/gpt-5[thinking=high]' "say hi"
malvin --model pi:local/ollama/qwen2.5:1.5b "say hi"
malvin admin models codex:
malvin admin models agy:
malvin --model='agy:gemini-4-hydrogen[effort=high]' "say hi"
malvin admin models --refresh pi:
malvin --model=codex:gpt-5.6 Hello
malvin --model='codex:gpt-5.6[thinking=high,service=priority]' Hello
malvin --model grok:sonnet-4 admin models             # Current: footer shows grok:sonnet-4
malvin --model grok:sonnet-4 plan.md
```
