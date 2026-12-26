# malvin (top-level CLI)

malvin is a non-interactive research and coding agent. It runs agent sessions against a workspace through the Cursor SDK (`grok:` models via a Node bridge to `@cursor/sdk`), the official TypeScript/npm Pi agent (`pi:` models via RPC) or a local Codex app-server (`codex:` models via `codex app-server`). Each agent-backed invocation creates an isolated run directory under `~/.malvinconf/logs/<hash>/` and records prompts, stdout, and artifacts there. When the workspace root contains a non-empty `AGENTS.md`, malvin embeds it in `header.md` via `{{ agents_insert }}` so every fresh-header session sees that guidance without relying on Cursor rule auto-load.

malvin supports only Linux and macOS. A build for any other platform stops with a compile error (`compile_error!` in `src/lib.rs`). The code therefore uses Unix process groups, signals, and `libc` directly, and it has no fallbacks for other platforms.

## How to read this documentation

- **Humans:** skim **Commands**, then open `malvin <COMMAND> --doc` for the workflow you need.
- **Agents:** treat each `--doc` file as a self-contained contract for that command; global flags and run-directory rules live in this file.
- **Help vs doc:** `malvin --help` lists flags; `--doc` explains behavior, logs, and when to use each command.

## Usage

```text
malvin [OPTION]... [REQUEST]...
   or: malvin [OPTION]... <COMMAND>
```

These forms are mutually exclusive: pass request(s) **or** a subcommand, not both on one synopsis line. `malvin --help` uses the same two-line usage.

Bare `malvin REQUEST` runs autonomous routing (`router_a`, then `router_a_2`, optional `router_b`, then `router_c` when `router_b` ran, then `router_summarize`). Without `--gates` that sequence runs once when `router_a_2` or `router_c` emits `__MALVIN_DONE__`. If `router_c` omits the marker, another full iteration starts while the `--max-loops` budget (default 999) remains. With `--gates`, a gate failure starts another full iteration until that budget is spent. A lone-line `__MALVIN_DONE__` in the `router_a_2` reply skips `router_b` and `router_c`. Malvin counts the marker only when it is the last non-blank line of the reply and is not inside a fenced code block (opened by ```` ``` ```` or `~~~`). A marker quoted inside a fence, or followed by more text, has no effect. Gates run only after that marker, or after the same marker in the `router_c` reply. `router_a_2.md` asks for that marker only on an impasse. Multiple `REQUEST` arguments each run as an independent default-route invocation (new run directory, its own router run, summarize). With no request and no subcommand, malvin prints a short command catalog and exits 0. `malvin -g` without a request runs the gate-fix workflow (fixed request `Get the gates to pass.` with `--gates` on). The `admin` subcommand covers operator maintenance; `malvin admin` alone likewise prints its command catalog and exits 0.

## Commands

| Command | Purpose |
|---------|---------|
| *(default)* | `malvin REQUEST` — each outer iteration starts a new agent for aggregated `header` + `router_a`, then `router_a_2`, then optional `router_b` and `router_c` on that agent; exit `router_summarize` on the iteration that ends the run. A `router_c` reply that omits `__MALVIN_DONE__` starts another iteration while the budget remains. The budget is `--max-loops N` (default `DEFAULT_MAX_LOOPS`, 999) |
| `malvin -g` | Fix quality gates via the default router with fixed request `Get the gates to pass.` (no positional request) |
| `admin` | Operator maintenance (`models`, `remotes`, `reset-herdr`/`rh`) |

Per-command documentation: `malvin <COMMAND> --doc` (embedded from `assets/prompts/docs/<command>.md`). The default-route contract (`router.md`) is printed after this overview when you run `malvin --doc`.

## Global options

`--doc` is a true global: it may appear before or after any subcommand, including `admin`.

Agent-session flags (`--model`, `--gates`, `-q`, `--max-backend-retries`, `--ml=N`, …) apply to `malvin REQUEST` and `malvin -g`. The `admin` help listing omits them; pass `--model` before `admin models` only when you want to set that command’s `Current:` footer.

### `--remote=PROVIDER:SERVICE[KEY=VALUE,...]`

Run the invocation on a remote machine instead of on this one, then apply its file changes and copy its run logs back. Applies to `malvin REQUEST` and `malvin -g`. A remote is written `PROVIDER:SERVICE[KEY=VALUE,...]`, the same shape as a `--model` id (`provider:model[key=value,...]`). `malvin admin remotes` lists the remotes and their suboptions, much as `malvin admin models` lists the ids `--model` accepts. The only remote is `modal:sandbox` (provider `modal`, service `sandbox`), which runs in a Modal Sandbox: `--remote=modal:sandbox` (or `--remote modal:sandbox`) uses default resources, and `--remote=modal:sandbox[gpu=...,ncpu=...,mem=...,timeout=...]` chooses the Sandbox's GPU, CPU count, memory, and lifetime for this run; each suboption is optional and the order does not matter (for example `--remote=modal:sandbox[timeout=2h,gpu=A100]`). A name listed in `[aliases.remotes]` in `~/.malvinconf/config.toml` expands to its value first (see **Home config**). Any other remote exits 1, including a bare `modal` without its service. See **Running on Modal** below for the suboptions, setup, what is uploaded, how results return, and what is rejected.


### `-q` / `--quiet`

On the default router (`malvin REQUEST` and `malvin -g`), print only the text between `__MALVIN_DM_START__` and `__MALVIN_DM_END__` fences to process stdout. Startup chrome, agent stream, heartbeats, prompt-name lines, and fence markers are omitted from stdout. The process still prints one `TIMING` line and one `COST` line at the end (see session footnotes). A DM is a direct message explicitly fenced by the agent; `-q` does not select the final answer automatically. Ask the agent to send its answer in a DM when you want that answer on stdout. Each agent reply is read on its own, with the same rules as `[dm].on_emit`: a DM is printed only when its closing marker is in the same reply, a DM whose opening marker sits inside a fenced code block is not printed, and an unclosed code fence or DM in one reply does not affect later replies. Run-dir logs and stderr are unchanged.

### `-qq` / `--very-quiet`

On the default router (`malvin REQUEST` and `malvin -g`), suppress all process stdout, including DMs and the closing `TIMING` and `COST` lines. Repeat `-q` as `-qq`, or use `--very-quiet`. Run-dir logs and stderr are unchanged.

### `--model <MODEL>`

Model id for agent-backed commands. Default: `grok:auto` (or `[agent].model` in `~/.malvinconf/config.toml`). Prefixes: `grok:` for the Cursor SDK backend; `pi:<provider>/<model>` for the official TypeScript/npm Pi agent (RPC; uses env keys or credentials already stored by Pi; keyless locals are `pi:local/<provider>/<model>`); `codex:<model>` for a local Codex app-server; `claude:<model>` for the Claude Agent SDK; `agy:<model>` for the Google Antigravity CLI `agy` in headless mode (model names from `agy models`, such as `agy:gemini-4-hydrogen`; uses the CLI's Google sign-in via OS keyring service `gemini` / account `antigravity`, or file/`AGY_ADC_AUTH`/`GEMINI_API_KEY` fallbacks). An unprefixed name is looked up in `[aliases.models]` in the home config. Optional bracket overrides select thinking / speed where the backend supports them, for example `grok:claude-opus-5[effort=high,fast=true]` or `pi:openai/gpt-5[thinking=high]` or `agy:gemini-4-hydrogen[effort=high]` (see `malvin admin models --doc`). Each bracket key may appear only once; `claude:opus[effort=high,effort=low]` exits 1. A single model id may not contain `,` or whitespace outside its brackets, because `,` separates ids in a list: `claude:op us` and `claude:opus,grok:auto` used where one id is expected (`--resolve`, an `[aliases.models]` target, or one entry of `[agent].model`) are errors. `[agent].model` and `[agent].model_lite` take a TOML array of ids, such as `model = ["claude:opus", "grok:auto"]`; a plain string is one id, so `model = "claude:opus,grok:auto"` is rejected like any other invalid model id, with an error that names the array form. Legacy `prime:`, `mini:`, and `rpi:` ids are rejected.

`--model` may be repeated among multiple REQUESTs: each use applies to the REQUESTs after it, up to the next `--model` (REQUESTs before the first `--model` use the first one). Every value is validated, whether or not a REQUEST follows it. A second or later `--model` that applies to no REQUEST (for example, `malvin a.md --model=claude:haiku --model=claude:sonnet`) exits 1 rather than being ignored.

A `--model` value may list several ids separated by commas, for example `--model=claude:opus,grok:auto`. malvin runs each task with the first usable id and moves to the next id when the current one fails for one of two reasons. The first reason is an account refusal: insufficient funds, a usage or session limit, or a required plan upgrade. Such a model is tried again, from the start of the list, by the next task. The second reason is a backend that is not installed: a missing `codex` binary, a missing Pi agent, an SDK bridge for `claude:` or `grok:` that is absent and cannot be installed, a missing `agy` binary, or a missing `ollama` binary. Such a model is blacklisted for the rest of the run. Every later task, REQUEST, and meta-loop pass in the same malvin invocation skips it without trying it again, and so do request-summary and fact-agent workers started after the model was blacklisted. A worker that discovers a missing backend blacklists the model only for itself. A backend that is not installed is never retried, regardless of `--max-backend-retries`. When every id in the list in effect is blacklisted, malvin stops the run with an error that begins `ABORT: every model in`. Any other failure ends the task without trying the next id.

### `--no-emit`

Disable delivery of direct messages (DM fences) through the configured `[dm].on_emit` command in `~/.malvinconf/config.toml` for this invocation. The `on_emit` command ignores a DM fence whose opening marker sits inside a fenced code block, so a quoted example is not delivered. Each finished direct message is delivered once, with or without `-q`. Under `--remote=modal:sandbox`, the Sandbox forwards each finished direct message to the local malvin, which runs `on_emit` on your machine. Direct messages still appear in the normal output and logs.

### `--no-auto-costs`

Skip the in-process cost-setup workflow for this invocation. When `auto_setup_costs` is enabled and the selected model's per-token rates are missing or stale (see `costs_updated` below), `malvin REQUEST` and `malvin -g` otherwise render `set_costs.md` and run that request on the default router, with harness gates off, before init bootstrap and before the request. The workflow runs inside the current process and edits `~/.malvinconf/config.toml` only. If it fails, malvin warns and continues with the configured rates. Models priced live by their provider (`pi:openrouter/...`, `pi:portkey/...`) never run it. Cannot be combined with `--refresh-costs`.

### `--refresh-costs`

Run the cost-setup workflow for the active model (the first model of `--model`, or the configured default) now, even when its rates are recent and even when `auto_setup_costs = false`. `malvin --refresh-costs` and `malvin --refresh-costs --model=MODEL` refresh and exit. `malvin --refresh-costs REQUEST` refreshes, then runs the request as usual; `malvin --refresh-costs -g` refreshes, then runs the gate-fix workflow. A model priced live by its provider has nothing to refresh, and malvin says so. Rejected together with `--no-auto-costs` or `admin`.

### `costs_updated` (date of token-cost rates)

Each per-model cost table records when its rates were looked up, as a TOML date:

```toml
[agent.claude.fable]
costs_updated = 2026-12-22
usd_per_megatoken_in = 10.0
```

malvin writes this line itself after a cost-setup workflow completes and the model has rates: it replaces an existing `costs_updated` line in that table or inserts one right after the table header, and leaves every other line, including comments, unchanged. A quoted `"2026-12-22"` is also accepted. Rates are stale once they are one calendar month old (rates dated 2026-11-22 are stale from 2026-12-22; rates dated January 31 are stale from February 28, or 29 in a leap year). A table without `costs_updated`, or with a value that is not a date (malvin warns about that), counts as stale, so the next run with that model refreshes it once. A failed workflow leaves the old date, so the next run tries again.

### Outer router iteration

Bare `malvin REQUEST` and `malvin -g` use an outer-loop budget set by `--max-loops N` (a positive integer; default `DEFAULT_MAX_LOOPS`, 999). Without `--gates` the router stops after one iteration when `router_a_2` or `router_c` emits `__MALVIN_DONE__`. If `router_c` omits that marker, another full iteration starts while the budget remains; the last iteration stops after summarize. With `--gates`, gates run after that marker, and a gate failure starts another full iteration until that budget is spent. `--max-loops` applies to `malvin REQUEST` and `malvin -g`; `malvin admin` subcommands reject it. A value that is not a positive integer is an error.

### `-g` / `--gates`

Inject workspace check command text into agent prompts and run workspace gates after `router_a_2` emits `__MALVIN_DONE__` or after `router_c` emits `__MALVIN_DONE__`. Off by default. When `--gates` is set and `.malvin/gates` is missing, malvin runs the init workflow first (default router with request from `init_constraints.md`, harness gates off) to discover and write `.malvin/gates`. `-g` / `--gates` may appear several times among multiple REQUESTs; like `--model`, it applies to the REQUESTs listed after it (REQUESTs before the first `-g` run without gates). For example, `malvin --ml=3 --model=opus a.md b.md --model=sol -g c.md` runs `a.md` and `b.md` with opus and no gates, and `c.md` with sol and gates, on every meta-loop pass. A `-g` bundled in a short-flag cluster such as `-qg` counts the same as a standalone `-g`: it applies to the REQUESTs after it. If no REQUEST follows any `-g` (for example, `malvin a.md -g`), the flag applies to every REQUEST, as if it had been written first. On bare `malvin REQUEST`, `-g` / `--gates` runs workspace `.malvin/gates` at those points. A pass ends the run successfully after `router_summarize` and does not start another iteration. A failure starts another full router iteration while the outer loop count is below `max_loops`, and on the last iteration ends the run with a workspace gate error after `router_summarize`. With the default `--max-loops` of 999, a run retries after a gate failure until the budget is spent. `malvin -g` without a request runs the gate-fix workflow with this flag on and fixed request `Get the gates to pass.` When work runs, check text is still injected into the work prompt. Agent prompts may still include available `.malvin/gates` guidance when this option is off.



### `--max-backend-retries <N>` (default: 3)

Stop after N consecutive identical backend errors (spawn, header, or prompt), with 1s / 3s backoff between tries. N must be at least 1. When the flag is omitted, `[agent].max_backend_retries` from `~/.malvinconf/config.toml` is used. The old names `--max-acp-retries` and `[agent].max_acp_retries` still work; malvin warns once when the config file uses the old key. Distinct errors reset the consecutive counter, and so does a gap of more than 60 seconds since the previous error, so a rare error that recurs over a long job does not end it. Among successes, only a successful prompt turn clears it; a successful respawn or header delivery does not. For keyless local providers (`pi:local`, `pi:ollama`, and similar), malvin also stops after 10 backend errors or 5 minutes without a successful turn, even when the errors differ. Fail-fast classes (billing, usage limit or session limit, invalid model, a backend that is not installed, and similar) still exit immediately.

### `--ml=N`

Run the meta-loop N times. After every REQUEST in the invocation has run once, start again from the first REQUEST until the sequence has run N times — as if the same command line were re-invoked. `N` is a positive integer. `N=inf` repeats forever. The default is `1` (a single pass). A failing REQUEST stops the process (the loop does not continue past an error). Cost setup, when needed, and init bootstrap, when needed, each run once at the start of the process. Applies to `malvin REQUEST…` and `malvin -g`.

### Session names

For `malvin REQUEST` and `malvin -g`, malvin assigns a unique five-character session id (`[a-z0-9]`) and acquires a session name lock before substantive work.

Malvin registers the top-level process under this id in a per-user registry at `~/.malvinconf/names/<ID>` (one line: holder PID). If another live malvin process already holds the same id, the new invocation exits immediately with status 1. Stale or abandoned name files left by crashes, `SIGKILL`, or partial writes are reclaimed automatically on the next acquire — no manual cleanup under `~/.malvinconf/names/`.

Session names are independent of the workspace-scoped `.malvin/acp_spawn/<slot>.lock` files (one live agent/bridge session per lock slot in a workspace). Two malvin processes with different session ids may both register names and hold live sessions in the same workspace concurrently; only one process may hold each lock slot at a time.

`.malvin/acp_spawn/` holds ephemeral PID lock files at the workspace **git root** when `cwd` is inside a git work tree; outside git, locks and quality-gate lists live under `~/.malvin/acp_spawn/` and `~/.malvin/gates/` (shared). Advice and workspace config copies remain `{cwd}/.malvin/advice.md` and `{cwd}/.malvin/config.toml`. Legacy `{cwd}/.malvin/checks` files are read as a fallback until migrated; new writes always target the resolved root.

Any lock whose holder PID is dead (or whose contents are not a valid PID) is safe to delete manually. Lock files are not version-controlled; if they were accidentally committed, run `git rm -r --cached .malvin/acp_spawn/`. Malvin reclaims stale locks automatically on startup in a workspace (directory sweep after early-exit paths such as `--doc`, bare help, and missing-request short help) and when a slot is acquired; live sessions are never disturbed.

`--doc`, `--advice`, `--credits`, `--help`, `--version`, and `malvin` with no subcommand do not acquire or release a name lock.

### `--doc`

Print built-in documentation and exit. Does not spawn an agent or create a run directory under `~/.malvinconf/logs/`.

- `malvin --doc` — this overview, then the default-route contract (`router.md`).
- `malvin <COMMAND> --doc` — documentation for that subcommand (`malvin admin --doc` for `admin`, `malvin admin models --doc` for `models`).

Other subcommand arguments (for example `<REQUEST>`) are not required when `--doc` is set. Argument validation still runs first: invalid values or combinations (for example `--model foo:bar`, or `-g` or `--remote` with `admin`) exit 1 with the error instead of printing documentation.

### `--advice`

Print an embedded advice document for `TAG` to stdout and exit, or list available tags when `TAG` is omitted. Does not spawn an agent or create a run directory under `~/.malvinconf/logs/`.

- `malvin --advice` — prints how to open a full document (`malvin --advice TAG`), then a `TAG: Description` heading line, then one `<tag>: <description>` line per TAG (description at most 7 words).
- `malvin --advice TAG` — body of the matching file under `assets/prompts/advice/*.md`.
- Each document’s TAG is the filename without `.md`: lowercase letters, digits, and underscores, starting with a letter, at most 32 characters (examples: `doc_design` for `doc_design.md`; `scholar` for `scholar.md`; `report` for `report.md`). Every `.md` file in that directory is listed; rebuild absorbs added or renamed files.
- The first line of each advice file must be `description: ...` (value at most 7 words). The build fails if that line is missing or malformed; the listed description is the value after `description:`.

Other subcommand arguments are not required when `--advice` is set.

### `--credits`

Print credits for the published ideas malvin builds on (embedded from `assets/prompts/docs/credits.md`) to stdout and exit. Does not spawn an agent or create a run directory under `~/.malvinconf/logs/`. Other arguments (for example `<REQUEST>`) are ignored when `--credits` is set.

## Quality gates (`.malvin/gates`)

When `--gates` is set and `.malvin/gates` is missing, malvin runs the init workflow first: it renders `init_constraints.md` (cwd as `repo_root_path`) and invokes the **default router** with harness gates off to discover and write `.malvin/gates`.

With `--gates` and an existing `.malvin/gates`, malvin runs workspace quality gates from that file at the repo git root (one shell command per non-empty, non-comment line). Full-line comments starting with `#` are ignored. `malvin -g` without a request always enables this harness.

`malvin REQUEST` does not require `.malvin/gates` at startup and may run outside a git repo. With `--gates` on `malvin REQUEST`, malvin runs workspace gates after `router_a_2` emits `__MALVIN_DONE__` or after `router_c` emits `__MALVIN_DONE__`. A pass stops the run. A failure repeats the full router iteration until `max_loops` (default 999) and then fails the run (see the default-route section of `malvin --doc`). Without `--gates` (the default), malvin does not run those checks on the default route. It still starts another iteration when `router_c` omits `__MALVIN_DONE__` and iterations remain. `header.md` notes about gates lines remain advisory when a workspace happens to have gates; they are not a startup requirement for those commands.

### `-h` / `--help`

Print help for the top-level CLI or a subcommand (`malvin <COMMAND> --help`).

### `-V` / `--version`

Print malvin’s version.

## Run directories and logs

Every agent-backed command creates `~/.malvinconf/logs/<hash>/<timestamp>_<token>/`. The `<timestamp>` (`YYYYMMDD_HHMMSS`) is in **UTC**, as are the stamps in other malvin-made file names (for example `config.toml.invalid.<timestamp>_<id>`). Timestamps at the start of log lines (`YYYYMMDD.HHMMSS.mmm`) and the header's date are in local time. On a host west of UTC, an evening run's directory therefore carries the next day's date. Typical files:

| File | Role |
|------|------|
| `plan_<random>.md` or `request.md` | Copy of user input for this run |
| `router_<n>.log` | Transcript for outer iteration n (`router_a`, `router_a_2`, optional `router_b`, optional `router_c`, and exit summarize when that iteration ends the run). The first file is `router_1.log` |
| `stdout.log` | Tee of agent stdout — **narrative** channel |
| `trace.jsonl` | Audit record (sdk-shaped JSONL; Pi and Codex events are mapped into the same shapes) — **authoritative** for semantics (tool names, order, and success or failure; shrink/fork; LLM usage). It holds only a short summary of each tool call's input |
| `tool_io.jsonl` | Full input, output (at most 8 KiB), and exit code where available, of each tool call. See "Narrative vs audit" below |
| `prompts.log` | Outgoing prompts (names only) |
| `quality_gates.log` | Workspace gate commands and output when gates run |
| `run_timing.json` | Wall/LLM timing, token/step aggregates, and optional cost. Written when each agent session ends, and also when malvin exits with the run still open (for example after Ctrl-C), so an interrupted run keeps the totals that its COST line printed. For `claude:` models, a turn that never finishes (Ctrl-C, or an agent session that dies) still counts the usage of its API calls so far, although its output tokens may be somewhat undercounted |
| `_run/exp_log_*.md` | Experiment / gate-loop logs (`exp_log_<run>.md` scaffold; `exp_log_<run>_g<n>.md` for outer iteration n — kept, never truncated) |
| `result.md` | `ABORT:` prefix stops workflows that check it |

### Session footnotes (`TIMING` / `COST`)

When an agent workflow is about to exit, malvin prints one footnote pair. That print is outside `--ml`: a finite count returns after N passes, `--ml=inf` returns only when a request fails, and the lines are also printed on interrupt. They are not printed at the end of each request. `wall` is the elapsed time of this malvin process. Token counts, step counts, tool time, LLM wait, and dollars are the sum across init, every request, and every meta-loop cycle. Carried totals inside one session are not counted twice. The lines go to process stdout under `-q`; `-qq` / `--very-quiet` suppresses them on stdout. They are appended to the active `stdout.log` when a run directory is open:

```text
TIMING: wall = … llm_wait = … …
COST: steps = N tokens_in = X tokens_out = Y cache_read = A cache_write = B cost_in = … cost_out = … cost_read = … cost_write = … cost_tot = …
```

Durations on the `TIMING` line are seconds. A span of 0 ms prints as `0.0s`. A span from 1 ms through 49 ms prints as `<0.1s`. From 50 ms upward, the value rounds to the nearest tenth of a second (`50` ms is `0.1s`; `23451` ms is `23.5s`).

- **`steps`:** Approximate count of agent steps. Cursor SDK counts SDK `onStep` boundaries; the other backends (`pi:`, `codex:`) derive steps from assistant replies and tool-call batches (one batch of parallel tool calls counts as one step). Raw tool-call counts are not printed as `steps`.
- **`tokens_in` / `tokens_out`:** Numeric when the backend reports usage. Cursor SDK folds one `result.usage` (`TokenUsage`) per `send` into these fields (cache read/write counted in `tokens_in`). When usage is absent, fields stay `n/a`.
- **`cache_read` / `cache_write`:** Separate cache token totals from the same usage objects when reported (`cacheReadTokens` / `cacheWriteTokens`). Still included in `tokens_in`. When absent, fields stay `n/a`.
- **`cost_in` / `cost_out` / `cost_read` / `cost_write` / `cost_tot`:** Estimated USD from per-model rates in `~/.malvinconf/config.toml` × token counts / 1e6. Rates are dollars per million tokens (`usd_per_megatoken_*`) under `[agent.<provider>.<name>]` for the run model (e.g. `[agent.grok.auto]` for `grok:auto`):
  - `cost_in = usd_per_megatoken_in ×` non-cache input tokens `/ 1_000_000` (stored `tokens_in` minus `cache_read` / `cache_write`)
  - `cost_out = usd_per_megatoken_out × tokens_out / 1_000_000`
  - `cost_read = usd_per_megatoken_cache_read × cache_read / 1_000_000`
  - `cost_write = usd_per_megatoken_cache_write × cache_write / 1_000_000`
  - `cost_tot` = sum of the four components
  All rates default to `0`, so with unset rates the estimate is `0` (shown as `0.0000`), not `n/a`. Set rates for a non-zero estimate. When usage was never observed, cost fields stay `n/a`. Each rate must be a finite number `>= 0`; a negative, NaN, or infinite rate is rejected with a warning, and the whole `[agent.<provider>.<name>]` rate table is then treated as unset.
- **What the cost figures mean (rate policy):** COST is the API-equivalent value of the tokens a run used, not an invoice. It is meant to be comparable across models and backends. When a model is billed through a subscription or an included quota (for example, a Claude Max plan, a Cursor plan's included pool, or an Antigravity `agy` Google AI plan), the marginal cash cost may be $0. In that case, store the provider's standard pay-as-you-go list rates anyway, as a shadow price. Store `0` only for self-hosted models (local, Modal, or other servers you run). With a `0` rate, runs on a subscription model would report $0 next to the same model on a paid route, and their usage would be missing from cost records. A config entry may instead record `0` on purpose, to count subscription usage as free; if so, it should say so in a comment.

### Narrative vs audit (trust rule)

Each run writes two parallel channels with different contracts, plus the data of its tool calls:

- **`stdout.log` (narrative):** lossy, human-oriented lines with who-tags (`m|`, `t|`, `u|`, `b|`, `a|`, `r|`, …); `r|` marks untagged output relayed from a `--remote=modal:sandbox` Sandbox. Use for skimming a run and vocabulary/ordering checks. An `a|<provider>:<model>` line (for example `a|grok:auto`) is written each time a fresh agent context is started.
- **`trace.jsonl` (audit):** machine-authoritative JSONL (bridge events such as `assistant` / `thinking` / `tool_call` / `progress` / `run_done`). Use for which tools ran and whether they succeeded, shrink/fork events, and gate-loop audit tooling. Each `tool_call` record keeps the backend's real tool name in `name` and a backend-independent name in `tool` (`shell`, `read`, `write`, `edit`, `delete`, `grep`, `glob`, `web_search`, `web_fetch`, `todo`, `agent`, `task_control`, `skill`, `tool_search`, `monitor`, `schedule`, or `other`), so `grep '"tool":"shell"'` finds every shell command whatever the backend.
- **`tool_io.jsonl` (tool inputs and outputs):** written beside each `trace.jsonl` and matched to it by `toolCallId`. A call normally has two records: `"phase":"start"` with the full `input`, and `"phase":"complete"` or `"error"` with the `output`. An input that arrives or changes later appears in the finish record. A call that never finishes has only a start record, and a finish record without `output` means that the backend supplied none (Codex does this for commands that print nothing). `outputBytes` is the length of the output before shortening; when `outputShortened` is true, `output` keeps the beginning and the end, with a note of how many bytes were left out. Images and audio are replaced by their size. `exitCode` appears only when the backend reports one separately (Codex and Cursor shell commands); for other backends, look in the output text. `outputBytes` counts what malvin received: a backend may already have shortened a long output, which it usually says in the output text. `backendTruncated` appears when Cursor reports that it did so. A tool call ID can repeat within a file when a run has several `agy:` sessions, so use the order of the records too. Before anything is written, malvin replaces the values of environment variables whose names contain `API_KEY`, `TOKEN`, `SECRET`, `PASSWORD`, or similar with `[REDACTED:NAME]`, if the value has at least 12 characters and no spaces. **Other secrets, such as a password read from a file, are not recognized and are stored as they appear.** The file is readable only by its owner. Set `tool_io = false` under `[logs]` in `~/.malvinconf/config.toml` to turn this recording off.

Consumers must know which file to trust for which question. Named types live in `src/observability/` (`ObservabilityChannel`, `AuditEventKind`).

## SDK drain idle (Cursor / Pi / Codex)

While waiting for the next Cursor SDK bridge, Pi RPC, or Codex app-server line, malvin applies a **per-event** idle budget. There is no total-prompt wall clock: a turn may run as long as the backend keeps emitting events or its sandbox processes keep showing progress. Every backend session must implement the `TurnTimeoutExtension` trait (`src/backends/bridge_sdk/turn_timeout.rs`, no default methods), which reports open tools (`tools_in_flight`).

| Clock | Meaning | Default |
|-------|---------|---------|
| Idle budget | Max silence since the last successful bridge/Pi event (or since the wait started) | `MALVIN_SDK_DRAIN_IDLE_TIMEOUT_MS` (600000 ms) |
| Slice | How long to block on one read before sampling sandbox child health | `min(60000 ms, idle remaining)` |
| Health extend | If sandbox PIDs (excluding malvin itself) show CPU / ctxt / thread progress (`StillBusy`), refresh the idle budget; I/O-bound work with open tools is treated like `StillBusy` | — |

Missing a line for the full (possibly health-extended) idle window fails with `bridge timed out … without a bridge event (bridge quiet; …)` — that is the hung/stalled bridge signal (no NDJSON lines, including heartbeats). Local stdout heartbeats (`Starting`, …) do **not** reset drain idle.

The Cursor SDK bridge also emits automatic `{ "event": "progress", "kind": "heartbeat" }` lines when a run is in flight and no SDK message/step has been forwarded for 15s. Those `progress` events reset the per-event idle budget like any other bridge line (they are recorded in `trace.jsonl`, not teed to narrative stdout).

**Differentiation:** continuing heartbeats (or other bridge lines) ⇒ SDK bridge alive, keep waiting; full idle window with no bridge lines ⇒ quiet/hung bridge, fail and tear down. Open tracked tools additionally remap sandbox `AppearsHung` → `StillBusy` as a backup when the event loop cannot heartbeat during I/O-bound work.

**Limitation:** work backgrounded outside the bridge sandbox process group (for example a nested Docker `malvin` after the outer shell tool call has already completed) is not visible to child-health sampling. That case relies on the outer SDK run staying open so automatic `progress` heartbeats (or other bridge events) keep arriving inside the idle budget. Once `run_done` fires, progress stops; further silence still hits idle.

## Agent containment and memory limit (`mem_limit_gb`)

On Linux, malvin runs each agent session in its own cgroup v2. It does this by launching the agent through `systemd-run --user --scope` in a transient unit named `malvin-agent-<malvin pid>-<n>.scope`, with `MemoryMax` set to `mem_limit_gb`, `OOMPolicy=continue`, and `Delegate=yes`. Some systemd releases do not accept `OOMPolicy` on scopes. When the startup check fails with `OOMPolicy=continue`, malvin logs `systemd-run`'s error as a warning and checks again without that property. If that works, scopes start without `OOMPolicy`. malvin still detects OOM kills itself, through `memory.events.local`, and ends the session. A small shim (`malvin __agent-cgroup-leaf`) first moves the agent into the scope's `agent` sub-cgroup and then runs it, so the scope itself holds no processes and can give sub-cgroups their own memory limits. Every process the agent starts stays in the scope, including one that calls `setsid()` or is reparented to init. When the session ends normally, on an error, or on SIGTERM, malvin writes `cgroup.kill` so that no descendant outlives it. The kernel enforces the memory limit. When the scope's own limit triggers an OOM kill, or the kernel OOM-kills one of the session's own agent processes for any reason, malvin ends the whole session and records reason `cgroup_oom_kill` in the run's sandbox OOM marker. (malvin reads `memory.events.local` for this, so a nested session that hits its own, smaller limit does not end the outer session.) While the cgroup is active, the kernel's `MemoryMax` is the only memory limit; malvin's 500 ms watcher only looks for those OOM kills and for the session's exit.

**Nested malvin.** When an agent runs malvin, the inner malvin sees that it is inside a malvin `agent` sub-cgroup. Instead of starting a new systemd scope, which systemd would place beside the outer one, it creates `malvin-nested-<inner pid>-<n>/` inside the outer scope, with `memory.max` set to its own `mem_limit_gb`, and runs its agent in that directory's `agent` sub-cgroup. Nesting can go deeper in the same way. As a result:

- the inner session's memory counts against the outer limit as well as its own, so the smaller limit wins;
- ending the inner session kills only the inner session, and malvin then removes its directory;
- ending the outer session kills every nested session too.

If the inner malvin cannot create its directory, or the outer malvin is an older release that runs agents at the scope's top level, the inner malvin uses process-group containment inside the outer cgroup. It never starts a separate scope while it is inside a malvin cgroup. `MALVIN_NO_CGROUP=1` has the same effect for the inner malvin alone.

**If malvin itself is killed with SIGKILL**, it cannot write `cgroup.kill`. The agent's leader process receives SIGKILL from its parent-death signal, but the rest of the scope keeps running. The next malvin session started by the same user removes such leftovers: when it starts an agent, it kills every sibling `malvin-agent-<pid>-<n>.scope` whose malvin process no longer exists and that still holds processes. A nested malvin does the same for `malvin-nested-*` directories of inner malvin processes that no longer exist.

**Limits of this containment.** It contains ordinary programs, not an agent that deliberately escapes. The agent runs as the operator's user, who owns these cgroups. It can raise `memory.max` on its own cgroup, move a process into another cgroup it creates, or start `systemd-run --user` (as a scope or a service) to put work outside the session. Those processes are not limited and are not killed when the session ends. Files in a tmpfs such as `/dev/shm`, or in `/tmp` when it is a tmpfs, count against the memory limit of the cgroup that wrote them and keep counting after that session ends, until they are deleted. In process-group containment, by contrast, malvin counts only the memory of processes.

malvin checks once per process whether systemd user scopes work. If the check fails, malvin logs `systemd-run`'s exit status and error output as a warning. They do not work on macOS, without a running systemd user manager (`systemctl --user` reports "Failed to connect to user scope bus"), when `MALVIN_NO_CGROUP=1`, or in test mode. The user manager can also stop partway through a run, for example when the kernel kills it under memory pressure, which also ends every running agent scope. So before each scoped spawn, malvin tries to connect to `$XDG_RUNTIME_DIR/systemd/private`. If nothing answers, it runs the startup check again. If that also fails, malvin stops using scopes for the rest of the process, logs a warning, and starts the agent without `systemd-run`. If `systemd-run` exits before the agent starts, and the user manager is confirmed to be unreachable, malvin stops using scopes in the same way. The spawn then fails with an error that names the scope wrapper, and the next retry runs without a scope. In those cases malvin falls back to process-group containment: process group, descendant scan, and session affiliation. Under process-group containment, a descendant that starts its own session and is reparented can survive teardown, and malvin enforces the memory limit itself: every 500 ms it sums the memory of the agent's processes (the agent's process group, its descendants, and processes affiliated with the session; not malvin itself and not malvin's own workers, such as the request summary worker) and ends the session when the sum exceeds `mem_limit_gb` (reason `memory_limit`), or when the sum cannot be measured three times in a row (reason `measurement_fail_closed`). On Linux it uses each process's USS (memory not shared with other processes, from `/proc/<pid>/smaps_rollup`). When it cannot read that for a process, it uses that process's RSS. On macOS it uses RSS from `ps`. The kill warning, the `memory_metric` field of the sandbox OOM marker (`USS`, `RSS`, or `USS+RSS` when both kinds were summed), and the heartbeat's `sandbox:` field all name the metric that was measured.

## On/off environment variables

Every `MALVIN_*` variable that switches something on or off follows one rule: the switch is on when the variable is set to a non-empty value other than `0`. So `MALVIN_NO_HERDR=1` turns Herdr off, while `MALVIN_NO_HERDR=0`, `MALVIN_NO_HERDR=` and an unset variable leave it on. The rule covers `MALVIN_NO_CGROUP`, `MALVIN_NO_HERDR`, `MALVIN_NO_HERDR_LINGER`, `MALVIN_FORCE_STDOUT_TEE`, the build-time `MALVIN_DISABLE_LLD` and `MALVIN_DISABLE_DYNAMIC_RPATH`, and the test-only switches.

## Environment variables

These `MALVIN_*` variables change malvin's behavior; the last rows are set by malvin for the `[dm].on_emit` command. On/off variables follow the rule above. Other `MALVIN_*` names are internal (passed between malvin processes or used by tests).

{{ env_settings }}
## Home config (`~/.malvinconf/config.toml`)

`~/.malvinconf/` holds malvin's per-user state: `config.toml`, the optional `AGENT.md`, `local_llms.json`, `logs/`, `names/`, and `sdk-bridges/`. If `config.toml` stops being valid TOML during a session, malvin moves it to `config.toml.invalid.<timestamp>_<id>` beside the original, prints a warning that names that file, and writes a default config in its place. Older releases used `~/.malvin_home/`. On startup, when `~/.malvin_home/` is a real directory, malvin renames it to `~/.malvinconf`, or, if `~/.malvinconf` already exists, merges its contents in (files from `~/.malvin_home/` win on conflict). It then leaves a symlink at the old path, so malvin processes still running an older build keep working.

If you create `~/.malvinconf/AGENT.md`, malvin inserts its text into the agent's prompt right after `header.md`, in every workspace. The text is inserted verbatim, so `{{ ... }}` is not expanded. A missing or blank file adds nothing. This file is separate from a workspace's own `AGENTS.md` (plural), which malvin embeds inside `header.md`.

Top-level keys include `mem_limit_gb` (a positive whole number of GiB, without a unit suffix; when unset, the default is half the host's RAM in whole GiB, at least 1 and at most 4, and the config file malvin creates leaves it unset; any other value is reported with a warning that quotes it, and the default is used), `theme`, and `auto_setup_costs` (default `true`). When enabled, a `malvin REQUEST` run whose selected model has no `usd_per_megatoken_*` table (an explicit table with every rate `0`, as for self-hosted models, counts as configured) renders `set_costs.md` and runs that request on the default router (harness gates off) before the main request; `--no-auto-costs` skips that workflow for one run. Cursor cost rates `usd_per_megatoken_in`, `usd_per_megatoken_out`, `usd_per_megatoken_cache_read`, and `usd_per_megatoken_cache_write` (dollars per million tokens; all default `0`) live under per-model tables such as `[agent.grok.auto]` (model id `grok:auto`). A model id with bracket overrides needs its own table, named with the brackets, such as `[agent.claude."opus[effort=medium]"]`. The overrides may be listed in any order: `[agent.claude."opus[fast=true,effort=medium]"]` also applies to `claude:opus[effort=medium,fast=true]`. These keys were formerly named `usd_per_microtoken_*`; malvin warns about each model table that still uses the old names, with a message saying to rename them, and reads that table's `usd_per_megatoken_*` keys only. A table with an invalid rate (such as a negative one) is skipped with a warning; other models' rates still apply. Sections include `[agent]`, `[logs]`, and optional `[aliases.models]` (map short unprefixed names to full model ids for `--model` / `[agent].model`, e.g. `astra = "pi:openrouter/openai/gpt-astra"`) and `[aliases.remotes]` (map short names to full `--remote` values, e.g. `big = "modal:sandbox[gpu=A100,mem=32]"`, so `--remote=big` means `--remote=modal:sandbox[gpu=A100,mem=32]`). An alias matches only the whole value: `--remote=big[timeout=2h]` exits 1 with a message saying so, and an alias may not be named after a built-in remote provider such as `modal` or contain `:`, `[`, `]`, `,`, or `=`; model aliases may not contain `:` either. An invalid alias entry is skipped with a warning; the other entries still work. The older `[nicknames]` table was renamed to `[aliases.models]`; malvin rejects a config that still has it, with a message saying to move its entries, whether or not `--model` is given. Whole-number keys (`context_size`, `[agent].max_backend_retries`, `[logs].max_count`, `[logs].max_age_days`, `[logs].trim_age_days`) work the same way as `mem_limit_gb`: an invalid value is reported, and only that key falls back to its default. `[logs].max_bytes` is a string made of a whole number and a case-sensitive unit (`B`, `KB`, `MB`, `GB`, `TB`, `KiB`, `MiB`, `GiB`, or `TiB`), such as `"20GiB"`. Throughout malvin, `KiB`, `MiB`, `GiB`, and `TiB` are powers of 1024 and `KB`, `MB`, `GB`, and `TB` are powers of 1000, and sizes that malvin prints use the binary units; an empty string turns off log pruning entirely. An invalid `max_bytes` (for example `"4gib"`, `4294967296`, or `"1.5GiB"`) is also reported, and only `max_bytes` falls back to `20GiB`; the other `[logs]` keys keep their configured values.

## Local LLMs (`~/.malvinconf/local_llms.json`)

Malvin runs keyless local models through `pi:local/<provider>/<model>` (keyless providers: `ollama`, `llamacpp`, `mistralrs`). The operator’s curated registry lives at `~/.malvinconf/local_llms.json`. When that file lists one or more models, `malvin admin models` keeps only those keyless-local ids (cloud providers are unchanged). When the file is missing or `"models"` is empty, listing stays unfiltered (every reachable local model appears).

### Schema

```json
{
  "models": [
    {
      "id": "ollama/malvin-qwen14:latest",
      "source": "qwen2.5-coder:14b",
      "notes": "optional free-text"
    }
  ]
}
```

- **`id`** (required): Pi-style `provider/model` (no `pi:` / `local/` prefix). Display and CLI use `pi:local/<id>`.
- **`source`** (optional): upstream pull tag or weights origin used to install the model.
- **`notes`** (optional): why this model is kept (host RAM, FT results, tool support, and so on).
- **`context_size`** (optional, positive integer): per-model override of `context_size` from `~/.malvinconf/config.toml`. Malvin writes it as `contextWindow` (and one quarter of it as `maxTokens`) into Pi’s `models.json` for sessions on this model. Reasoning models that think before answering (for example Qwen3) need a large value, at least 32768; the server’s own context (`num_ctx`, `llama-server -c`) must be at least this large.

### Agent workflow (install / configure)

When the operator asks to find, install, or configure a local LLM via the normal malvin interface:

1. **Research** size and tool support against host RAM (`Sandbox memory` / machine GiB). Prefer Ollama library tags or a Modelfile wrapper with `PARAMETER num_ctx` equal to the model’s effective context size: its `context_size` in `local_llms.json` when set, otherwise `context_size` in `~/.malvinconf/config.toml`. For reasoning models, set a per-model `context_size` large enough that one quarter of it covers thinking plus the answer. Ollama returns thinking in a `reasoning` field that Pi does not display, so a too-small budget can end a turn with an empty answer. When that happens, malvin stops with the error "output cap reached while thinking; raise `context_size` for this model" and a nonzero exit code instead of retrying.
2. **Install** with the provider CLI (Ollama: `ollama pull <tag>`, or `ollama create <name> -f Modelfile`). Malvin does not bundle a download subcommand.
3. **Configure** by upserting an entry in `~/.malvinconf/local_llms.json` (create the file with the schema above if missing). Keep only models the operator wants listed.
4. **Verify** with `malvin admin models pi:local` (keyless-local catalogs are always live-fetched when the provider is listening; cloud providers still use the daily cache / `--refresh`) and a short `malvin --model=pi:local/<provider>/<model> …` probe when appropriate.
5. **Remove** by deleting the Ollama tag (optional) and removing the matching object from `local_llms.json`.

Runtime auto-start / idle stop for Ollama is separate (local LLM manager under `~/.malvinconf/`); the JSON file is the curated catalog, not the process supervisor. Malvin auto-starts only Ollama. Other keyless providers (`llamacpp` at `http://127.0.0.1:8080/v1`, `mistralrs`) must already be listening, for example under a launchd user agent; use them when a model needs a runtime Ollama cannot provide (such as a vendor fork of llama.cpp).

On a small host, a resident server of one provider can exhaust GPU memory for another (on Apple silicon the log shows `kIOGPUCommandBufferCallbackErrorOutOfMemory`). Malvin then fails with `Compute error` or `unexpected Content-Type application/x-ndjson` (after `--max-backend-retries` identical errors, or the local cap of 10 errors / 5 minutes) and adds a hint pointing here. Stop the other server (for example `launchctl bootout gui/$UID/<label>`), run `ollama stop <model>` to unload the failed runner, and retry.

Small local models have limits of their own. Models below about 7B parameters, or without the `tools` capability (for example Gemma 3 4B), can answer questions but should not be expected to edit files; many of them never make a tool call. `malvin REQUEST` sends a long header and runs several turns, so on local models it is slow and often times out. The default route puts the request text (up to 8 KB) into the prompt for `pi:` models, which saves them a tool call. When a local model spends its whole output budget thinking and returns no answer or tool call, malvin stops the turn with an output-cap error; raise `context_size` for that model.

## Log retention

After most agent-backed commands create a new run directory and emit the startup `Command:` line, malvin adds up the sizes of the finished runs of all projects under `~/.malvinconf/logs`. If the total is at most `max_bytes` (default `20GiB`), malvin deletes nothing. Only when the total is larger does it prune, according to the `[logs]` settings in `~/.malvinconf/config.toml`: it trims the files inside older runs (`trim_age_days`, described below), deletes runs that exceed `max_count` or `max_age_days`, and then, if the total is still over `max_bytes`, deletes more as described below. An empty `max_bytes` means that malvin never prunes, whatever the other settings are. Every run that is still in progress is protected during prune, including runs of other projects: each run directory holds an `owner.pid` file naming its malvin process, and prune skips the run while that process is alive. Runs in progress do not count toward the limits, so a very large active run does not cause finished runs to be deleted; the logs may exceed the limits until that run ends. `max_bytes` applies to all projects together, so the oldest runs are deleted first whichever project they belong to. `max_count` applies to each project's log folder (`~/.malvinconf/logs/<hash>/`) separately. On the default route the prune runs in the background, so the agent does not wait for it; malvin waits for it before exiting and prints its result line, if any, at the end of the run. These limits also apply to the logs of a workspace whose directory is missing, because a missing directory may be an unmounted disk or a moved project. The one exception is a workspace under the system temporary directory that no longer exists: malvin deletes all of its logs at the next prune. When the total is still over `max_bytes`, malvin first deletes rebuildable build output from anywhere in its finished runs, oldest run first, and stops as soon as the total is within the cap. Build output means files of at least 64 KiB that are ELF binaries (shared libraries and executables), `ar` archives (including Rust `.rlib`), Rust `.rmeta` metadata, or Python wheels (`.whl`). Only if that is not enough does it delete whole finished runs, oldest first, and it stops as soon as the total is within the cap. If a run cannot be deleted, malvin reports the error and deletes no more runs for size during that prune. The count and age limits also delete the oldest runs first. This keeps run records (logs and evidence files) much longer when agents leave builds in a run directory. Other large files, such as data sets, are not recognized as build output, so a finished run that holds them can still cause older runs to be deleted. When only build output was removed, the result line reads `Removed rebuildable build output from older run logs (~N freed)`; otherwise it gives the number of runs deleted. Set `max_count = 0` for unlimited run count. Agent-backed commands (including `malvin REQUEST` and `malvin -g`) ensure the home config file exists with defaults. A `config.toml` that already sets `max_bytes` keeps its value after an upgrade. Earlier versions applied that value to each project separately, so you may need to raise it.

**Trimming old runs.** At each prune, before it applies the other limits, malvin permanently deletes the bulky and binary files inside finished runs that are older than `trim_age_days` (default 7; `0` disables trimming). While all logs together are within `max_bytes`, there is no prune, so nothing is trimmed. Runs in progress are never trimmed. These files are always kept, whatever their size:

- at the top of the run directory: `*.md` (including `plan_*.md` and `notes.md`), `router_*.log`, `command.log`, `prompts.log`, `malvin_error.log`, `quality_gates.log`, `run_timing.json`, `request_summary.txt`, `status_summary.txt`, `sandbox_oom.json`, `work_dir`, and `owner.pid`;
- `main/stdout.log`, `main/trace.jsonl`, and `main/tool_io.jsonl`;
- `_run/exp_log_*.md` and `_run/understanding.md`.

Any other file is kept only if it is at most 64 KiB and is text, meaning valid UTF-8 without zero bytes. Symbolic links are kept and never followed, and nothing outside the run directory, such as the project named in `work_dir`, is touched. Each trimmed run gets a `log_trim.txt` that records when it was trimmed and how much was deleted; malvin does not examine that run again. If a file cannot be read or deleted, malvin prints a warning, leaves out `log_trim.txt`, and tries again at the next prune. When files were deleted, malvin prints `Trimmed large and binary files from old run logs (~N freed)`. To keep a large or binary file for longer than `trim_age_days`, copy it out of the run directory.

## External dependencies

- **Rust**: ≥ 1.95 (`rust-version` in this package; crates.io `0.2.6` declared 1.96). With an older rustc, `cargo install malvin` fails.
- **Node.js**: ≥ 22.13 with `npm` (≥ 22.19 for `pi:`, which runs Pi 1.x), needed at run time only by `grok:` and `pi:` models. Building malvin does not need Node. `codex:` models do not need Node.
- **Cursor SDK**: `@cursor/sdk` via `bridges/cursor-sdk-bridge/`. The compiled bridge is embedded in the malvin binary. The first time a `grok:` model runs, malvin writes it to `~/.malvinconf/sdk-bridges/cursor-sdk-bridge/` and runs `npm ci --omit=dev` there; later runs reuse that install until the bundled lock file changes. A repo checkout whose `bridges/cursor-sdk-bridge/` already has `node_modules` is used in place. Node is found via `MALVIN_NODE`, `PATH`, or the Cursor `agent` install; npm via `MALVIN_NPM`, next to that Node, or `PATH`. `MALVIN_CURSOR_SDK_BRIDGE` overrides the bridge path. `grok:` models also need a Cursor API key (`CURSOR_API_KEY`, or `CURSOR_AGENT_API_KEY` / `AGENT_API_KEY`). `malvin admin models` lists Cursor models via the bridge when possible; falls back to `agent` / `cursor-agent` on `PATH` if the SDK path fails.
- **Claude Agent SDK**: `claude:` models run through `bridges/claude-sdk-bridge/`, which is embedded and installed the same way as the Cursor bridge. Agents inherit malvin's environment. Before the model sees a tool result, the bridge replaces the value of every environment variable whose name contains `API_KEY`, `APIKEY`, `TOKEN`, `SECRET`, `PASSWORD`, `PASSWD`, `CREDENTIAL` or `PRIVATE_KEY` (values of at least 12 characters, without whitespace) with `[REDACTED:<NAME>]`. This applies to the output of every tool, so `env`, or `cat` of a file that exports keys, no longer sends the keys to the model provider or writes them to transcripts and malvin logs. Commands that use the variables still work, because the shell expands them; only the displayed output changes. Other backends do not redact.
- **OpenRouter**: `OPENROUTER_API_KEY` when using `pi:openrouter/…` models.
- **Pi**: `pi:` models run the official npm package `@earendil-works/pi-coding-agent` in RPC mode. Malvin does not install it. It uses `MALVIN_PI` (path to the package's `cli.js` or `rpc-entry.js`) when set, and otherwise looks for the package in `./node_modules`, `~/.malvinconf/sdk-bridges/node_modules`, and the npx cache (`~/.npm/_npx`). If none is found, `pi:` runs fail with a hint to install it (for example `npm install --prefix ~/.malvinconf/sdk-bridges @earendil-works/pi-coding-agent`). Provider keys come from Pi’s env vars or credentials already stored under Pi’s auth path (`PI_CODING_AGENT_DIR` / `~/.pi/agent`).
- **curl**: used for local-model probes (Ollama) and pricing catalogs (OpenRouter, Portkey).
- **Codex**: `codex:` models require a separate `codex` binary (`PATH` or `MALVIN_CODEX`; not bundled) and a Codex login (`codex login`, `OPENAI_API_KEY`, or `$CODEX_HOME/auth.json`).
- **pre-commit**: optional; malvin does not install hooks automatically.

## Request syntax

Several commands accept positional request arguments. Each `<REQUEST>` is **one shell argument**; quote it when the text contains spaces. Malvin does not join multiple unquoted shell words into a single request. Multiple `REQUEST` arguments each run independently (new log directory, one router pass, summarize). You can interleave them, for example `malvin "plain" -g "spark"`, which runs `plain` without gates and `spark` with gates.

| Command | Path argument | Work directory |
|---------|---------------|----------------|
| `malvin REQUEST…` | Existing `.md` file path (no whitespace; case-sensitive `.md` suffix; `./` and `..` are allowed) reads that file; nonexistent `.md` paths are literal text; an existing `.md` file that resolves outside the current directory (including through a symlink) exits 1 before any REQUEST runs | Parent of the file, or `.` for literal text |

Examples:

```text
malvin "fix the typo"
malvin "Hello" "Research the topic"
malvin "Write a function" "What time is it?" "Find a bug" "Summarize in report.md"
malvin "explore API boundaries"
malvin "plain task" "another plain"
malvin request_1.md request_2.md
```

## Gate-loop commands

`malvin -g` without a request is a thin wrapper: it composes a fixed request (`Get the gates to pass.`) and invokes the **default router** with `--gates` on. When `.malvin/gates` is missing, malvin runs the init workflow first, then this gate-fix workflow (see **Quality gates** above).

See the default-route section of `malvin --doc`.


## Running on Modal (`--remote=modal:sandbox`)

`malvin --remote=modal:sandbox ...` runs the same command in a [Modal Sandbox](https://modal.com/docs/guide/sandboxes) instead of on this machine. The stream, the run logs, and the file changes match a local run. Every other flag and argument is passed to the remote malvin unchanged; `--remote` itself is not.

- **Setup**: Node.js ≥ 22.13 with `npm` on this machine (malvin installs the Modal JS SDK under `~/.malvinconf/sdk-bridges/modal-bridge/` with `npm ci`), and Modal credentials from `modal setup` (`~/.modal.toml`) or `MODAL_TOKEN_ID` plus `MODAL_TOKEN_SECRET`. Modal credentials never leave this machine.
- **Image**: malvin publishes a Modal image named `malvin-bin:<version>-<hash>`, built once and reused by later runs, which then start in seconds. On x86-64 Linux with glibc, the image contains this machine's own malvin binary. On other hosts, the image builds malvin with `cargo install malvin --version <same version>`, which works only for versions published on crates.io. The default base is `node:22-trixie-slim` (Debian 13, glibc 2.41) plus `git`, `curl`, Python 3, and `build-essential`. When this machine's glibc is newer than 2.41, the base is `ubuntu:26.04` (glibc 2.43) or `ubuntu:26.10` (glibc 2.44), and the image installs Node 22 from nodejs.org, because the official Node image cannot run a binary linked against a newer glibc. `codex:` models add the `codex` CLI and `pi:` models add the npm Pi agent, each pinned to the version installed on this machine (or `latest` when that version cannot be read).
- **What is uploaded**: in a git work tree, tracked and untracked-but-not-ignored files under the current directory (never `.git`); outside git, everything under the current directory except `.git`, `target`, and `node_modules`; if that is more than 1 GiB, malvin exits 1 before contacting Modal. If the directory has git metadata but git cannot list its files, malvin exits 1 instead of uploading, so gitignored files stay on this machine. Also uploaded: the five newest run directories of this workspace, `~/.malvinconf/config.toml`, `~/.malvinconf/AGENT.md` if it exists, and any REQUEST files. The workspace is unpacked at the same absolute path, with `HOME` set to the local home path, so log directories and HISTORY paths match a local run.
- **Credentials**: `CURSOR_API_KEY`, `CURSOR_AGENT_API_KEY`, `AGENT_API_KEY`, `CLAUDE_CODE_OAUTH_TOKEN`, and every Pi provider key (such as `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `OPENROUTER_API_KEY`, `DEEPSEEK_API_KEY`, `GEMINI_API_KEY`, and `HF_TOKEN`) are passed to the remote command when set, whichever model the run uses, and never written into an image. A `pi:` model whose provider has no credentials stops before the Sandbox starts. `codex:` models also get `~/.codex/auth.json`, and `pi:` models get Pi's `auth.json` and `models.json`. Anyone with access to the Modal workspace can, in principle, inspect a running Sandbox.
- **Results**: when the remote run ends, its changes come back as a git patch, and malvin prints which of these outcomes occurred:
  - The remote run changed no files.
  - `git apply` succeeded: the changes are in the working tree, unstaged.
  - `git apply` failed but `git apply --3way` succeeded: the changes are in the working tree **and staged in the index**.
  - The 3-way merge hit conflicts: conflict markers are left in the working tree, and the patch is also kept as `modal.patch`.
  - The patch could not be applied at all, or the directory is not a git repository: the working tree is untouched and the patch is kept as `modal.patch`.

  The new run directories are copied into this workspace's log directory. When the patch is kept, `modal.patch` goes into the newest of them, or into the workspace's log directory if none came back.
- **Exit status and failures**: `malvin --remote=modal:sandbox` exits 0 only when the remote malvin exits 0; otherwise it exits 1. A failed remote run still returns its changes and logs, applied as above, so check the working tree after a nonzero exit. If talking to Modal fails partway (for example an upload, download, or remote setup step fails), malvin prints the error and exits 1 without applying any changes or copying any logs.
- **Resources**: `--remote=modal:sandbox[gpu=...,ncpu=...,mem=...,timeout=...]` sets the Sandbox's resources for one run. Each suboption is optional, they may appear in any order, and an omitted one falls back to the `[modal]` setting of the same name in `~/.malvinconf/config.toml`, then to the built-in default. `malvin admin remotes` prints this list as a table.
  - `gpu`: `none` (default), a Modal GPU type such as `T4` or `A100` (`malvin admin remotes` lists the current types), or `TYPE:COUNT` for several GPUs (for example `T4:2`).
  - `ncpu`: number of CPU cores reserved for the Sandbox, a positive whole number (default 1).
  - `mem`: the Sandbox's memory in GiB, a positive whole number, at most 1048576, with an optional `G` or `GiB` suffix (default 8; for example `mem=16` or `mem=16G`). Other units follow the rule for `[logs].max_bytes`, so `16GB` means 16×10⁹ bytes, which is not a whole number of GiB, and is rejected. The remote malvin's `mem_limit_gb` is 2 less than this, or this machine's `mem_limit_gb` if that is smaller.
  - `timeout`: the Sandbox's hard lifetime (default 30 minutes, at most 24 hours). A bare number means minutes (`timeout=45`); the suffixes `s`, `m`, and `h` select seconds, minutes, and hours (`90s`, `45m`, `2h`).

  The brackets are shell glob characters, so quote the flag (`'--remote=modal:sandbox[gpu=T4]'`) if your shell complains or a file name could match it. malvin prints the resources it chose when the Sandbox starts, for example `Sandbox sb-… started (T4, 2 CPU, 8 GiB, timeout 10 min)`.
- **Remote output**: lines the remote malvin prints with a who-tag (such as `o|`) appear unchanged. Every other remote line, such as npm's `added 11 packages in 3s` or the remote agent's reply, is shown with the who-tag `r|`.
- **Lifetime**: Ctrl-C terminates the Sandbox. When the Sandbox reaches its `timeout`, Modal stops it mid-run, so no changes or logs come back, and malvin's error says the timeout was likely reached. At the start of each `--remote=modal:sandbox` run, malvin terminates Sandboxes left by this host's exited `--remote=modal:sandbox` runs.
- **Rejected**: `--ml=inf` and the `admin` subcommand exit 1 with an error before anything is uploaded. A finite `--ml=N` is allowed. With `--doc`, only the `admin` combination is still rejected; `--ml=inf` prints documentation.
- **Not supported, but not rejected**: local LLMs (`pi:local/…`, `pi:ollama/…`). The Sandbox runs no local model server, so a local-model run is expected to fail inside the Sandbox rather than at startup.

Optional settings in `~/.malvinconf/config.toml`:

```toml
[modal]
gpu = "none"            # default GPU: "none" (default), a type such as "A100", or "TYPE:COUNT"
ncpu = 1                # default CPU cores (default 1)
timeout = "30m"         # default hard Sandbox lifetime: minutes as an integer, or "90s" / "45m" / "2h" (default 30 minutes, at most 24 hours)
mem = 8                 # default Sandbox memory in GiB (default 8); the remote mem_limit_gb becomes mem - 2 if smaller
image = "python:3.12"   # replaces the default base; needs glibc at least as new as this host's, plus Node >= 22.13 with npm
setup = ["RUN pip install -r requirements.txt"]   # extra Dockerfile lines, cached by Modal
```

The older keys `cpu`, `timeout_h`, `memory_gb`, and `memory` are rejected with a message naming their replacements, `ncpu`, `timeout`, and `mem`.
