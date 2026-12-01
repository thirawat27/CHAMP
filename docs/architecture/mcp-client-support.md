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
