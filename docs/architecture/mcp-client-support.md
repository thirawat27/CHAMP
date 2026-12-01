# MCP client support — architecture note

Pass level: **Focus Mode** — one boundary (agent connector setup snippets + Settings → AI UI).
Date: 2026-12-01. Status: **implemented** in this worktree; verification results at the bottom.

## 1. Scope and evidence

| Area | Evidence |
|---|---|
| MCP transport | `src-tauri/src/agent/http.rs` — POST JSON-RPC, "MCP Streamable HTTP, JSON responses only", bearer token, 127.0.0.1 |
| Client snippets | `src/utils/agentSnippets.ts` (+ `.test.ts`) |
| Settings UI | `src/components/settings/AgentConnectorSection.tsx`, `src/styles/settings.css`, `src/styles/statusbar-forms.css` (`select.input`) |
| Strings / guide | `src/i18n/translations.ts`, `src/manual/content.ts` (agent section) |
| Prior context | `docs/architecture/addons-mcp-roadmap.md` (implemented) |

Skipped: backend agent internals (no backend change needed), Rust tests (untouched).

## 2. Confirmed facts

- The MCP server is **client-agnostic**: any client that speaks Streamable HTTP with an
  `Authorization: Bearer` header works. "Supporting a new vendor" is a frontend snippet + UI
  entry only — no Rust change.
- Config shapes diverge per client; keys were verified from upstream docs (2026-12-01), never guessed:
  - Claude Code / Qwen Code / Gemini CLI / iFlow: `<bin> mcp add --transport http --scope user … --header "Authorization: Bearer …"`.
    Gemini CLI defaults to **project** scope, so `--scope user` is explicit.
  - CodeBuddy (Tencent): name and url come **after `--`**; flags before it.
  - Codex: TOML `[mcp_servers.champ]` with `http_headers`.
  - Cursor / Trae: `mcpServers.<name>.url` + `headers`. Trae pastes via Settings → MCP → Add Manually.
  - VS Code: `servers` + `inputs` promptString (no token in the committed file).
  - Windsurf: rebranded to **Devin**; config moved to `mcp_config.json` with `url` + `transport: "http"`
    (not the old `serverUrl`). Legacy `.windsurf` paths are imported for rules only.
  - Cline: requires explicit `"type": "streamableHttp"`; omitting it falls back to legacy SSE.
  - Zed: top-level key is `context_servers`, not `mcpServers`; remote entry = `url` + `headers`.
  - Claude Desktop: stdio-only config → `mcp-remote` bridge, pinned exact version.
- The old UI was a flat `flex-wrap` chip row (5 chips). At 14 clients it would wrap to ~4 rows and
  push the snippet/test steps down — the overflow the owner asked about.

## 3. Decisions (owner, 2026-12-01)

1. **Coding tools only.** CHAMP is a developer tool; chat apps (Cherry Studio, Chatbox, DeepChat)
   are out of scope even though they speak MCP. DeepSeek/Kimi/GLM are models, not clients.
2. **Grouped dropdown** replaces the chip row: one `select.input` with `optgroup` per category
   (CLI / IDE / Desktop / Other). Constant height regardless of client count; keyboard-native.
3. **Generic JSON** entry (`type: "http"` + `url` + `headers`) covers every unlisted client.
4. **Qoder excluded for now**: its docs confirm `url` and auto-detection of Streamable HTTP, but
   `headers` support is implied, not documented. No guessed snippet ships.

## 4. Open questions

- Qoder: does a remote entry accept `headers`? Verify in the app (Settings → MCP → Add custom MCP)
  before adding a dedicated entry. Until then Generic JSON is the path.
- Trae: official docs pages render client-side and could not be fetched; the `url` + `headers`
  shape was confirmed via a third-party integration guide. Re-verify against docs.trae.ai when
  reachable.
- Windsurf legacy installs (pre-rebrand) still read `~/.codeium/windsurf/mcp_config.json` with
  `serverUrl`; the shipped snippet targets the current Devin format. If users report old-install
  failures, consider a second legacy entry.

## 5. Verification (2026-12-01)

- `pnpm lint` — 0 warnings, 0 errors.
- `pnpm build` (tsc + vite) — pass.
- `pnpm test:run` — 13 files, 131 tests pass (12 in `agentSnippets.test.ts`, written first, red → green).
- No Rust change; `cargo` checks not run (not needed).
- Snippets were not executed against the real third-party apps; formats come from upstream docs.
  The in-app "Test connection" button exercises CHAMP's side of the handshake.

## 6. Adding another client later

1. Verify the exact config shape from the vendor's docs (no guessing — same rule as pinned URLs).
2. Add the id to `AgentClientId`, a case in `agentClientSetup`, and the id to one group in
   `AGENT_CLIENT_GROUPS`; add a test asserting its distinctive keys.
3. No UI change needed — the dropdown renders groups automatically.

## 7. Full connection audit (2026-12-01, Focus Mode, owner request after the Qwen Desktop failure)

Server side (`agent/http.rs`, Direct): POST `/mcp` only (GET → 405 + `Allow: POST`, which the
Streamable HTTP spec permits and compliant clients tolerate); any `Origin` header → 403;
Bearer compared constant-time, 401 carries `WWW-Authenticate`; notifications → 202; no session
id required; protocol versions negotiated up to 2025-11-25. Nothing to change.

Per-client routes, re-verified against upstream docs on 2026-12-01 unless noted:

| Client | Route | Auth in snippet | Evidence |
|---|---|---|---|
| Claude Code | `claude mcp add --transport http --scope user … --header` | header | vendor docs (prior pass) |
| Qwen Code | `~/.qwen/settings.json` merge, `httpUrl` + `headers` | header | vendor docs + merged live on owner machine; **changed this session** from a CLI command that Desktop cannot run |
| Gemini CLI | `gemini mcp add --transport http --scope user … --header` | header | vendor docs |
| iFlow CLI | `iflow mcp add --scope user --transport http … --header` | header | vendor docs for each flag + published integration using the exact combination (mindlang.dev/docs/mcp) |
| CodeBuddy | `codebuddy mcp add --scope user --transport http --header … -- name url` | header | vendor docs (workbuddy.ai) |
| Codex | `~/.codex/config.toml` `[mcp_servers.champ]` `url` + `http_headers` inline table | header | learn.chatgpt.com/docs/extend/mcp (2026-12-01) |
| Cursor | `~/.cursor/mcp.json` `url` + `headers` | header | vendor docs (prior pass) |
| VS Code | `.vscode/mcp.json` `servers` + `inputs` promptString | prompted, not stored | vendor docs (prior pass) |
| Trae | Settings → MCP manual JSON `url` + `headers` | header | third-party guide (official page JS-rendered) |
| Windsurf (Devin) | `mcp_config.json` `url` + `transport: "http"` + `headers` | header | docs.devin.ai (2026-12-01) |
| Cline | `type: "streamableHttp"` + `url` + `headers` | header | docs.cline.bot (2026-12-01) |
| Zed | `context_servers` `url` + `headers` | header | zed.dev/docs/ai/mcp (2026-12-01) |
| Claude Desktop | `mcp-remote@0.15.2` bridge, `--header Authorization:${CHAMP_AUTH}` | env-substituted header | mcp-remote docs (prior pass); version pinned |
| Generic JSON | `type: "http"` + `url` + `headers` | header | de facto shape |

Findings:
- **Qwen Desktop command assumption** — High, fixed this session (file route + merge hint).
  Evidence: owner's PowerShell `qwen: not recognized`; Desktop ships no PATH CLI.
- Everything else in the table: no defect found; shapes match documented keys.
- Guide now tells users how to verify each connection (list commands / `/mcp` / IDE MCP panel)
  and what 401 vs 403 mean, so a failed setup is diagnosable without guesswork.

Open questions / verify-first:
- CodeBuddy also ships an IDE (VS Code fork); its MCP JSON shape is unverified. The CLI command
  is correct; IDE users would need a file route like Trae's. Proposed: verify then add a hint or
  second entry — not implemented.
- Qwen Desktop picking up the merged `mcpServers` needs an app restart; owner confirmation pending.
- Electron-based clients whose MCP client runs in a renderer could send `Origin` and get 403.
  All listed clients run MCP in node/native processes (Inferred); if a user reports 403 from a
  listed client, inspect that client's request headers first.

Risks (Low, accepted): client config files hold the token in plaintext (inherent to those
clients; VS Code route prompts instead); `mcp-remote` pin ages and must be bumped deliberately.
