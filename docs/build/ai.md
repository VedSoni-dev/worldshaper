# ws-ai: optional AI

The game is complete without it. Every request already has a procedural answer in play; ws-ai may replace it with a nicer one. What comes back is ws-types data, checked here and again by the sim like any import.

## API for the game and the Settings screen (all non-blocking)
```rust
// AppSettings::ai_provider, ai_model, ai_target. The old calls without a target still work.
let ai = Ai::start_with_target(s.ai_provider, &s.ai_model, &s.ai_target, cache_dir);   // Ai::start(model, dir) = Auto
ai.set_provider_target(provider, model, target);   // set_provider(provider, model) keeps the current target

ai.request(AiRequest::Enrich { id, words, draft });   // refused requests answer AiReply::Failed at once
while let Some(reply) = ai.poll() { /* send as Command::Ai(Box::new(reply)) */ }

ai.status();            // NoKey (no provider in use) | Ready | Busy(n) (also while a provider starts) | Offline | Capped
ai.provider_in_use();   // never Auto: what it resolved to, Off when nothing
ai.model_in_use();      // "" when none
ai.available();         // Vec<(AiProvider, bool, String)> in AiProvider::ALL order: would picking it work, and one plain sentence
ai.detect_agents();     // Vec<DetectedAgent { name, command, ready, note, verified }>
ai.test_provider();     // "Try it": one tiny request through the provider in use, never from the cache
ai.test_result();       // ProviderTest::Idle | Running | Done { ok, millis, sample, note }
ai.set_key(k)?; ai.clear_key(); ai.key_source(); ai.key_hint();              // the Claude API key, "…zz99"
ai.set_server_key(k)?; ai.clear_server_key(); ai.server_key_hint();         // the optional key of the player's own server
ai.last_error(); ai.stats(); ai.set_daily_cap(n);
```
Settings screen recipe:
- **Provider list**: one row per `available()` entry; the string is the status line as it is. Poll it while the screen is open (it refreshes itself on the AI threads when older than 10 s).
- **Any ACP agent**: list `detect_agents()`. Picking one writes its `command` to `ai_target` and calls `set_provider_target(Agent, model, &command)`. `ready == false` means something is missing and `note` says what. A typed command goes the same way. The `Agent` row of `available()` then reads "Gemini CLI is ready, with no tools and no files", "Sign in to Gemini CLI first, then try again", "gemini was not found on this Mac", and so on.
- **Any compatible server**: the address goes to `ai_target`, the optional key to `set_server_key`. The `Server` row reads "Connected to localhost:1234, using qwen2.5", "Nothing answers at …", "… wants a key", or what an address must look like.
- **Try it**: call `test_provider()`, then read `test_result()` each frame until `Done`. `note` is ready to show ("claude-haiku-5-5 answered in 0.8 s"); `sample` is a line the provider wrote. It waits for a provider that is still starting.
- `ai_target` must only ever come from what the player typed or picked. Never fill it from a world, a creation or any imported file.

`request`+`status`+`poll` measured at 3 to 4 µs worst case while the server was slow. Queue of 16 plus 2 in the air; more is refused at once.

## Providers
| Provider | How | Model when `ai_model` is empty |
|---|---|---|
| Auto | Local if Ollama is already running with a Qwen, else ApiKey if there is a key, else nothing. Never starts anything. | |
| Local | Ollama HTTP on 127.0.0.1:11434 (`GAME_AI_OLLAMA_URL`, this machine only). `/api/tags`, `/api/chat` with `format` = JSON schema. If Ollama is installed but not running, `ollama serve` is started as our child and stopped on exit or when another provider is picked. | largest general Qwen whose file is at most half of RAM |
| Claude | ACP over stdio: `npx --yes --prefer-offline @agentclientprotocol/claude-agent-acp@0.116.0`, with `CLAUDE_CODE_EXECUTABLE` = the player's own `claude` | `haiku` |
| ChatGpt | same, `@agentclientprotocol/codex-acp@2.13.0`, `CODEX_PATH` = the player's `codex`, `INITIAL_AGENT_MODE=read-only`, `NO_BROWSER=1` | the agent's default |
| Agent | Any program that speaks ACP on stdio, from `ai_target`. Split into words like a shell would (quotes, backslashes, leading `NAME=value`), then run directly: no shell, no pipes, no variables. Same lock-down as Claude and ChatGPT. | the agent's own (a Claude model name is passed to the Claude adapter) |
| Server | Any OpenAI-compatible endpoint from `ai_target`: `POST <base>/chat/completions`, `GET <base>/models`. A bare host means `/v1`. https only, except http to localhost, 127.0.0.1 or [::1]. Optional key in the Keychain (service `worldshaper`, account `server`, or `GAME_AI_SERVER_KEY`), sent as a Bearer token to that server only. Only contacted while it is the chosen provider. | the first model the server lists, else `default` |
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

## ACP agents (Claude, ChatGPT, any other)
JSON-RPC 2.0, one object per line: `initialize` (protocol 1, `fs` false/false, `terminal` false), `session/new` (empty 0700 temp cwd, no MCP servers), `session/prompt`, `session/update`. One warm process and session; a new session every 20 prompts.
- Sent to every agent except ChatGPT's adapter, and read by the Claude adapter (from its source): `tools: []`, `settingSources: []`, `strictMcpConfig`, `persistSession: false`, our system prompt instead of Claude Code's. Other agents ignore these.
- Every `session/request_permission` is answered with the agent's reject option. Any other request from the agent (files, terminal) gets "method not found". A `tool_call` update kills the agent; so does a timeout. A killed agent is started again before the next request.
- The child gets PATH, HOME, USER, LOGNAME, TMPDIR, LANG, LC_ALL, SHELL, its adapter variables and any `NAME=value` the player put in the command (never PATH, HOME, DYLD_*, LD_*, NODE_OPTIONS). No GAME_AI_KEY, no other keys. It runs in its own process group and is killed when the game exits or another provider is picked.
- Agents differ, so: lines on stdout that are not JSON are skipped; talk around the answer is thrown away and the first complete JSON object is parsed strictly; an agent that wants `authenticate` is never signed in by the game, it reads "Sign in to X first, then try again" (X is the name the agent gave itself); a start may take up to 3 minutes and reads as `Busy`; after a failed start the same reason stands for a minute instead of starting it again; an agent that refuses a second prompt in one session gets one retry in a new session and from then on a session per prompt.

### Detected agents
`detect_agents()` looks for known commands in PATH, /opt/homebrew/bin, /usr/local/bin, ~/.local/bin, ~/.npm-global/bin, ~/.volta/bin, ~/.bun/bin, ~/.cargo/bin, ~/go/bin, ~/.deno/bin, ~/Library/pnpm, ~/.opencode/bin and the newest nvm Node. Nothing is started.
Launch options come from the public ACP registry (`https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json`, read 2026-12-24), not from guesses:
- Run for real with this game (`verified: true`): **Claude Code** (through the pinned adapter).
- Options from the registry and command name from the published npm package, not run here: `gemini --acp`, `qwen --acp`, `copilot --acp`, `cline --acp`, `auggie --acp`, `droid exec --output-format acp-daemon`, `grok agent stdio`, `kilo acp`, `kimi acp`, `codebuddy --acp`, `qodercli --acp`, `dimcode acp`, `dirac --acp`, `pi-acp`, `glm-acp-agent`, `deepagents-acp`, `sigit`, `claude-agent-acp`, `codex-acp`, and Codex through its pinned adapter.
- Options from the registry, command name taken from the release archive, not run here: `goose acp`, `opencode acp`, `cursor-agent acp`, `kiro-cli acp`, `devin acp`, `junie --acp=true`, `amp-acp`, `vibe-acp`, `stakpak acp`, `vtcode acp`, `crow-cli acp`, `autohand --acp`, `kimchi --mode acp`, `antigravity acp --process-per-session`, `cortex acp serve`, `corust-agent-acp`, `fast-agent-acp -x`.
- Left out on purpose: agents whose command is an everyday word (bob, nova, pool, duo, muse, harn). The player can still type them.
To add one: a line in `KNOWN` in `provider.rs`.

## Any compatible server
Reply constraint, tried in this order and remembered per server: `response_format: json_schema` (strict) → `json_object` with the schema in the prompt → a single plain user message. A 400, 422 or 501 moves to the next. A server on this Mac is treated as a small model (short prompts, see below) and is not capped; an https server gets the full prompts and counts against the daily cap.

## Measured on this Mac (M-series, 16 GB), 2026-12-24
- Local, real `qwen2.5:1.5b` (the only Qwen installed), server started by the game: ready in 1.1 s, 1115 MB held. Enrich 5/5 valid, median 1.0 s. Dialogue 5/5, about 0.2 s. Flavor 3/5 (two lost a number and were refused), 0.36 s. World truth 5/5, 0.18 s. Quality: names and truths are usable, lore is generic, history rewrites wander. A 7b model should be the real target; not installed here, not measured.
- Claude, real, one prompt: agent ready in 5.8 s, a line in 0.85 s, valid and in character.
- Any ACP agent, real: Claude Code picked from `detect_agents()` and tried with `test_provider()`: 2.5 s from picking to an answer, the answer itself 0.83 s ("Claude Agent answered in 0.8 s").
- Any compatible server, real: Ollama's own `/v1` endpoint with qwen2.5:1.5b: connected, JSON-schema output accepted (no fallback needed), "Try it" 1.0 s cold and 0.2 s warm, Enrich 3/3 valid. The two fallbacks are tested against the mock only.
- ChatGPT: **not tested against the real Codex** (not installed). Tested only against the fake agent.
- 45 tests in 1.5 s against a mock HTTP server, a mock Ollama, a mock OpenAI-compatible server and a fake ACP agent (`tests/fake_acp_agent.py`, needs /usr/bin/python3). By hand, one at a time, with `-- --ignored --nocapture --exact`: `tests::providers::real_local_qwen`, `real_claude_smoke`, `raw_local_output`, `tests::anything::real_agent_from_the_detected_list`, `real_server_is_ollamas_openai_endpoint`.

## Small local models
They get short instructions, a trimmed draft and less to do (`Style::Small`): Enrich has no rules, Dialogue sees only the villager and the line (not the player's words), World returns only the truth and the settings stay procedural. Tune the four prompts in `SMALL_SYSTEMS`; check with `raw_local_output`.

## Known gaps
- Codex's own tools cannot be switched off through the adapter: it runs read-only and every permission is refused, but it may still read files before it is killed on its first tool call. Its answer can only reach the game as validated text.
- If the game is killed hard, an `ollama serve` we started keeps running until the next start: its pid, start time and owner are in `cache_dir/ollama-child.json`, and the next start stops exactly that process (same pid and start time, owner gone). An agent exits by itself when its stdin closes.
- Agents other than Claude Code are untested with the real programs (none is installed here). Their own tools cannot be switched off by us; they are refused, and an agent that uses one anyway is killed.
- An agent that needs an API key in its environment only gets it if the player writes `NAME=value` in the command, which is then stored in the settings file.
- A server on the local network (http://192.168…) is refused: plain http would carry what the player typed in the clear.
- `Auto` loads the local model into memory at start when Ollama is running.
- Each Claude run leaves one folder in `~/.claude/projects` holding only an empty `memory` folder. No transcript is saved (checked after the real run).
- The first Claude or ChatGPT start downloads the adapter with npx and needs the network; up to 3 minutes are allowed.
- Models other than Claude Haiku 5.5 through ApiKey must support `output_config.effort` and structured output.
- `AiReply` has no slot for dialogue intent/claims or Director prop deltas, so those parts of villagers.md 11 and director.md 10 are not produced.

## Mods on demand (`pack.rs`)
`Ai::request_pack(PackRequest)` answers with one `AiReply::Pack` per finished draft, each holding all drafts so far; laws carry `draft_tag(i)`. Leave `promises` empty and they are read off `words` on the AI thread. `Ai::repair_pack(id, failed)` is the one second attempt; the first draft is remembered as soon as it is written. The model's own rules push out inherited ones when a thing is full (8). What a breeding thing or an endless rule hands out is marked down to common stuff (`worth::gives_without_end`, `mark_down`). A small local model only names the draft and picks behaviours from the menu. Nothing here is trusted: every draft goes through the Proving Ground (docs/build/proving.md). Tested against the mock server only.

## Real models on whole mods (2026-12-24, `crates/ws-app/examples/mods.rs`)
| | Usable answers | Promises kept after proving | Beat the built-in draft | Time |
|---|---|---|---|---|
| qwen2.5:1.5b through Ollama, 30 prompts | 30 of 30 | 36/38 (built-in 36/38) | 28 of 30, on name and lore only | median 1.2 s, worst 3.6 s |
| Claude haiku over ACP, 8 prompts | 8 of 8 | 11/12 (built-in 12/12) | 7 of 8 | median 9.7 s, worst 14.4 s |

- **Qwen 1.5b** picks habits at random: a train that explodes when touched. A pick is now taken only where the built-in draft left a promise without a rule. It is good for names and one-line stories, nothing more.
- **Claude** is clearly better than the built-in imagination: parts and laws that belong together ("Memory Loaf" with its ash crumbs, a rain-shy fox with leaf piles and a charm). The built-in draft keeps the promises just as well, with plainer words. Its spell that "turns anger into butterflies" lost to the built-in one, which does it.
- Three faults of ours showed up and are fixed: rules naming the pack's own parts were thrown out before the parts existed, a richer draft could lose what the built-in one already did, and fitting a draft to its price threw away all its habits instead of the last ones.
- Requests spent: Qwen 34 (four prompts changed between two runs), Claude 12. Four of the 12 went out with garbage prompts because another process had overwritten the prompt file in the shared temp folder; they are not in the table. The repair turn (`repair_pack`) is tested against the mock only.
- Settings says this in one line per choice (`ws-ui` `ai_blurb`, `Ai::advice`).

