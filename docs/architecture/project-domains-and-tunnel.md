# Project domains without a port, and HTTPS Preview redirects — architecture note

Pass level: **Focus Mode** — one boundary (Caddy site generation + URL reporting + welcome page).
Date: 2026-12-01. Status: **implemented and live-tested** on Windows; results in §4.

## 1. Evidence checked

| Area | Files |
|---|---|
| Domain URLs | `src-tauri/src/projects.rs` (`domain_url`, `site_url`) |
| Caddy sites | `src-tauri/src/process/manager/caddyfile.rs`, `caddy.rs`, `ports.rs` |
| Welcome page | `src-tauri/src/process/manager/welcome.rs`, `mod.rs` (`refresh_welcome_page`) |
| Tunnel | `src-tauri/src/tunnel/mod.rs` (`ngrok http http://127.0.0.1:<port>`, no `--host-header`) |
| URL consumers | `envprofile.rs`, `agent/handlers.rs`, `agent/extended.rs`, frontend settings hint + guide |

## 2. Confirmed facts (live-tested, not inferred)

- Caddy accepts **comma-separated site addresses**: `http://*.localhost:80, http://*.localhost:8080 { … }`
  validates and serves both listeners with one `bind 127.0.0.1` (checked with the runtime caddy.exe).
- On Windows, a non-admin process can bind 127.0.0.1:80 when it is free. Linux without
  low-port rights cannot; macOS Mojave+ can. The bind-only probe decides per start.
- **ngrok preserves the public Host by default.** Through a real free-plan tunnel, PHP saw
  `HTTP_HOST=<name>.ngrok-free.app`, and a redirect built from the request host stayed on the
  ngrok domain. No `--host-header` change was needed in `tunnel/mod.rs`.
- Caddy's `php_fastcgi` **overwrites `X-Forwarded-Proto` with its own hop scheme** (`http`,
  since ngrok→Caddy is plain HTTP). Apps that trust proxies therefore still see `http` through
  the tunnel. Left as-is: changing it risks local behavior for a scheme nuance apps handle
  via their own proxy trust; the guide points at APP_URL/base-URL instead.
- The old welcome page linked projects with absolute `http://<folder>.localhost:<port>/` URLs —
  through the tunnel those links left the ngrok domain. That was the CHAMP-side cause of
  "ngrok redirects back to localhost".

## 3. Design

- `start_caddy` probes port 80 (`port_can_bind`), sets a process-wide `DOMAIN_PORT80` flag,
  and passes it to Caddyfile generation. The flag is cleared on Caddy stop or unexpected exit.
- `manager::domain_web_port(web_port)` is the single accessor every URL builder uses
  (welcome page, env profiles, agent `get_project` / `list_projects` / `get_environment`).
  `projects::domain_url` omits `:80`.
- Race safety: if Caddy dies before the web port accepts (port 80 grabbed between probe and
  bind), `start_caddy` regenerates without the port-80 listener and retries once. A slow but
  alive Caddy is never double-spawned.
- Welcome page: hrefs are always relative paths (`/folder/` or `/folder/public/`); the domain
  rides in `data-domain`, and the page's existing inline script upgrades hrefs only when
  `location.hostname` is localhost/127.0.0.1/*.localhost. No-JS and tunnel visitors keep
  working links; local visitors keep the domain-origin UX.
- Port 80 serves only the `*.localhost` domain site. `http://localhost/` (port 80) is not
  CHAMP's; the path site stays on the configured web port.

## 4. Live test results (Windows, real app + MCP connector + real ngrok tunnel)

- `http://tunnelprobe.localhost/` → 200, `HTTP_HOST=tunnelprobe.localhost`, `SERVER_PORT=80`.
- `:8080` still serves the same project; welcome page shows `data-domain="http://tunnelprobe.localhost/"`.
- MCP `get_project` returns the port-less URL; with port 80 held by another listener, Caddy
  still starts and the URL falls back to `:8080`; freeing port 80 and restarting brings it back.
- Through the public ngrok URL: PHP sees the ngrok host; `redirect.php`'s Location stayed on
  the ngrok domain; welcome links stayed relative; `/phpmyadmin/` through the tunnel → **403**.
- Not live-tested: the exact probe→bind race retry (non-deterministic window); covered by the
  busy-at-start fallback test plus unit tests. macOS/Linux behavior follows from the probe.

## 5. Open questions

- Apps pinned to `APP_URL=http://localhost…` still redirect home through the tunnel; that is
  app config, documented in the guide (HTTPS Preview tip).
- `X-Forwarded-Proto` overwrite (see §2) — revisit only if users need https-aware apps behind
  the tunnel without app-side proxy trust.

## 6. Reserved ngrok domain (same pass, owner request)

- `settings.ngrok_domain` (empty = random per start), written only by `set_ngrok_domain`
  (UI command, like the authtoken; MCP `update_settings` does not accept it).
  `start_https_tunnel` adds `--url=https://<domain>` when set; changing it stops a running
  tunnel so the shown URL always matches the setting.
- Live-verified 2026-12-01: with the owner's reserved domain saved, the tunnel opened on
  `https://top-deadly-squirrel.ngrok-free.app` (ready, 200), and the shop served through it
  with origin-following absolute URLs (`og:url` = the ngrok origin).
- UI: the domain form is collapsed behind a Set/Change button and renders as one row
  (`.https-tunnel-domain-row`); the rail stacks below the main at ≤1150px (default window
  is 1080) so a tall rail card cannot push the rest below the fold.
