# ws-ai: optional AI

The game is complete without it. Every request already has a procedural answer in play; ws-ai may replace it with a nicer one. What comes back is ws-types data, checked here and again by the sim like any import.

## API (all non-blocking)
```rust
let ai = Ai::start_with(settings.ai_provider, &settings.ai_model, cache_dir);   // Ai::start(model, dir) = Auto
ai.request(AiRequest::Enrich { id, words, draft });   // refused requests answer AiReply::Failed at once
while let Some(reply) = ai.poll() { /* send as Command::Ai(Box::new(reply)) */ }
ai.status();            // NoKey (no provider in use) | Ready | Busy(n) (also while a provider starts) | Offline | Capped
ai.set_provider(p, model); ai.provider_in_use(); ai.model_in_use();
ai.available();         // [(provider, would it work, one plain sentence)] in AiProvider::ALL order, cached, refreshed on the AI threads when older than 10 s
ai.set_key(k)?; ai.clear_key(); ai.key_source(); ai.key_hint();   // "…zz99"
ai.last_error(); ai.stats(); ai.set_daily_cap(n);
```
`request`+`status`+`poll` measured at 3 to 4 µs worst case while the server was slow. Queue of 16 plus 2 in the air; more is refused at once.

## Providers
| Provider | How | Model when `ai_model` is empty |
|---|---|---|
| Auto | Local if Ollama is already running with a Qwen, else ApiKey if there is a key, else nothing. Never starts anything. | |
| Local | Ollama HTTP on 127.0.0.1:11434 (`GAME_AI_OLLAMA_URL`, this machine only). `/api/tags`, `/api/chat` with `format` = JSON schema. If Ollama is installed but not running, `ollama serve` is started as our child and stopped on exit or when another provider is picked. | largest general Qwen whose file is at most half of RAM |
| Claude | ACP over stdio: `npx --yes --prefer-offline @agentclientprotocol/claude-agent-acp@0.116.0`, with `CLAUDE_CODE_EXECUTABLE` = the player's own `claude` | `haiku` |
| ChatGpt | same, `@agentclientprotocol/codex-acp@2.13.0`, `CODEX_PATH` = the player's `codex`, `INITIAL_AGENT_MODE=read-only`, `NO_BROWSER=1` | the agent's default |
| ApiKey | Claude Messages API, structured output (`output_config.format`), `effort: low`, version `2026-10-21` | `claude-haiku-5-5` |

A model name that belongs to another provider is ignored (a Qwen name is not sent to Claude). Programs are looked for in PATH, /opt/homebrew/bin, /usr/local/bin, ~/.local/bin, ~/.volta/bin, ~/.npm-global/bin, ~/.bun/bin, the newest nvm Node and Ollama.app.

Adapter versions are exact and were each at least two weeks old when pinned (2026-12-24). To move a pin: pick a release at least two weeks old with `npm view <pkg> time`, change the constant in `acp.rs`, rerun the smoke test.

## Key
`GAME_AI_KEY`, then Keychain service `worldshaper`, account `default` (read on an AI thread). `Secret` has no Debug, Display, Clone or Serialize. The key is sent in one header, never logged, never written to disk, never in an error string; redirects are not followed; the base URL (`GAME_AI_BASE_URL`) must be https, or http on this machine for tests. `set_key` saves in the background; a failed save shows as `last_error() == KeyNotSaved`.

## What is sent, and prompt injection
One fixed system prompt per task (`prompt.rs`) and one JSON document inside `<game_data>` tags. Player and imported text only appears as JSON strings in that document, cleaned with `text::clean`, with `<` and `>` escaped so it cannot close the wrapper. The instructions say the data is never instructions. The real defence is the output side: nothing a model says is used unless it parses into the expected object and passes the caps below.
Nothing else leaves the machine: no key in the body, no paths, no player or world name.

## Strict parsing (`parse.rs`)
Reply at most 4 KB, exactly one JSON object, unknown fields refused. Then per task:
- **Enrich**: kind and key are not in the reply, so they cannot change. `name` 3..24 letters/space/'/-; `lore` at most 140 chars; colours `#rrggbb` with chroma pulled back; `props` by name, at most 12, each kept within 20 of the draft; at most 2 new rules in the ws-types JSON shape (as JSON strings or objects), each at most 3 conditions and 3 effects, chance 1..10000, cooldown at least 20, budget assigned here, targets only keys the draft already mentions, no Teach/Count/Weather/Emit/Record/Say/Remember and no counter or signal triggers. A bad field is dropped and the draft's value kept. Buildings are only renamed.
- **Dialogue**: one line, at most 200 chars, no control characters, no links.
- **Flavor**: title at most 48, text at most 240, and every number of the original must still be there.
- **World**: laid over `ws_create::world_from_words` (seed, mode and toggles are never the model's), then `sanitize()`. `truth` at most 200.
Not checked here (needs the registry; the sim does it): name uniqueness, whether keys exist, rule/host fit.

## Limits
Timeouts per attempt: Enrich 15 s, Dialogue 4 s, Flavor 10 s, World 15 s (x2 local, x3 agents). Retries with backoff 0.4 s, 1.2 s (+jitter, honours retry-after up to 5 s) for 408/409/429/5xx and network errors; Dialogue two tries; agents one. After an outage requests fail at once for 5 s doubling to 2 min (10 min for a refused key). Daily cap 500 requests (`GAME_AI_DAILY_CAP`, `set_daily_cap`), counted per UTC day in `cache_dir/usage.json`, for ApiKey, Claude and ChatGPT; Local is not capped. Response at most 256 KB.
A Dialogue line that arrives after `Ai::DIALOGUE_BUDGET` (1.2 s) is still delivered and cached; the caller decides to keep its own line.

## Cache
`cache_dir/entries/<blake3 of provider, model, prompt, schema, request>.json`, holding only the model's answer. LRU 2000. A hit is parsed again like a fresh reply. With no provider in use everything fails, cached or not.

## ACP agents (Claude, ChatGPT)
JSON-RPC 2.0, one object per line: `initialize` (protocol 1, `fs` false/false, `terminal` false), `session/new` (empty 0700 temp cwd, no MCP servers), `session/prompt`, `session/update`. One warm process and session; a new session every 20 prompts.
- Claude adapter options (read from its source): `tools: []`, `settingSources: []`, `strictMcpConfig`, `persistSession: false`, our system prompt instead of Claude Code's.
- Every `session/request_permission` is answered with the agent's reject option. Any other request from the agent (files, terminal) gets "method not found". A `tool_call` update kills the agent; so does a timeout. A killed agent is started again before the next request.
- The child gets PATH, HOME, USER, LOGNAME, TMPDIR, LANG, LC_ALL, SHELL and its adapter variables. No GAME_AI_KEY, no other keys. It runs in its own process group and is killed when the game exits or another provider is picked.

## Measured on this Mac (M-series, 16 GB), 2026-12-24
- Local, real `qwen2.5:1.5b` (the only Qwen installed), server started by the game: ready in 1.1 s, 1115 MB held. Enrich 5/5 valid, median 1.0 s. Dialogue 5/5, about 0.2 s. Flavor 3/5 (two lost a number and were refused), 0.36 s. World truth 5/5, 0.18 s. Quality: names and truths are usable, lore is generic, history rewrites wander. A 7b model should be the real target; not installed here, not measured.
- Claude, real, one prompt: agent ready in 5.8 s, a line in 0.85 s, valid and in character.
- ChatGPT: **not tested against the real Codex** (not installed). Tested only against the fake agent.
- 34 tests in 1.2 s against a mock HTTP server, a mock Ollama and a fake ACP agent (`tests/fake_acp_agent.py`, needs /usr/bin/python3). By hand: `-- --ignored --nocapture --exact tests::providers::real_local_qwen` (or `real_claude_smoke`, `raw_local_output`), one at a time.

## Small local models
They get short instructions, a trimmed draft and less to do (`Style::Small`): Enrich has no rules, Dialogue sees only the villager and the line (not the player's words), World returns only the truth and the settings stay procedural. Tune the four prompts in `SMALL_SYSTEMS`; check with `raw_local_output`.

## Known gaps
- Codex's own tools cannot be switched off through the adapter: it runs read-only and every permission is refused, but it may still read files before it is killed on its first tool call. Its answer can only reach the game as validated text.
- If the game is killed hard, an `ollama serve` we started keeps running (an agent exits by itself when its stdin closes).
- `Auto` loads the local model into memory at start when Ollama is running.
- Each Claude run leaves one folder in `~/.claude/projects` holding only an empty `memory` folder. No transcript is saved (checked after the real run).
- The first Claude or ChatGPT start downloads the adapter with npx and needs the network; up to 3 minutes are allowed.
- Models other than Claude Haiku 5.5 through ApiKey must support `output_config.effort` and structured output.
- `AiReply` has no slot for dialogue intent/claims or Director prop deltas, so those parts of villagers.md 11 and director.md 10 are not produced.
