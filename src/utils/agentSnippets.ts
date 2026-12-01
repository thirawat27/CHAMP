/** Ready-to-paste MCP setup for common AI coding agents. */
export type AgentClientId =
  | "claude-code"
  | "qwen-code"
  | "gemini-cli"
  | "iflow"
  | "codebuddy"
  | "codex"
  | "cursor"
  | "vscode"
  | "trae"
  | "windsurf"
  | "cline"
  | "zed"
  | "claude-desktop"
  | "generic";

export type AgentClientCategory = "cli" | "ide" | "desktop" | "generic";

interface AgentClientSetup {
  id: AgentClientId;
  label: string;
  category: AgentClientCategory;
  /** Where to run or paste the snippet. */
  target: string;
  /** "command" runs in a terminal; "file" goes into a config file. */
  kind: "command" | "file";
  snippet: string;
  /** The snippet holds no token: the client asks for it when connecting. */
  promptsForToken?: boolean;
}

/** One dropdown optgroup per category; the order here is the display order. */
export const AGENT_CLIENT_GROUPS: { category: AgentClientCategory; clients: AgentClientId[] }[] = [
  {
    category: "cli",
    clients: ["claude-code", "qwen-code", "gemini-cli", "iflow", "codebuddy", "codex"],
  },
  { category: "ide", clients: ["cursor", "vscode", "trae", "windsurf", "cline", "zed"] },
  { category: "desktop", clients: ["claude-desktop"] },
  { category: "generic", clients: ["generic"] },
];

export const AGENT_CLIENT_IDS: AgentClientId[] = AGENT_CLIENT_GROUPS.flatMap(
  (group) => group.clients
);

const json = (value: unknown) => JSON.stringify(value, null, 2);

/** Exact version: `npx -y` would otherwise run whatever is newest, with the token. */
const MCP_REMOTE_PACKAGE = "mcp-remote@0.15.2";

export function agentClientSetup(id: AgentClientId, url: string, token: string): AgentClientSetup {
  const bearer = `Bearer ${token}`;
  switch (id) {
    case "claude-code":
      return {
        id,
        label: "Claude Code",
        category: "cli",
        target: "Terminal",
        kind: "command",
        snippet: `claude mcp add --transport http --scope user champ ${url} --header "Authorization: ${bearer}"`,
      };
    case "qwen-code":
      // Qwen Code Desktop ships no `qwen` command on PATH; CLI and Desktop both
      // read ~/.qwen/settings.json, so the file route works for both.
      return {
        id,
        label: "Qwen Code",
        category: "cli",
        target: "~/.qwen/settings.json (merge mcpServers)",
        kind: "file",
        snippet: json({
          mcpServers: { champ: { httpUrl: url, headers: { Authorization: bearer } } },
        }),
      };
    case "gemini-cli":
      return {
        id,
        label: "Gemini CLI",
        category: "cli",
        target: "Terminal",
        kind: "command",
        // Default scope is project; user scope makes every project see CHAMP.
        snippet: `gemini mcp add --transport http --scope user champ ${url} --header "Authorization: ${bearer}"`,
      };
    case "iflow":
      return {
        id,
        label: "iFlow CLI",
        category: "cli",
        target: "Terminal",
        kind: "command",
        snippet: `iflow mcp add --transport http --scope user champ ${url} --header "Authorization: ${bearer}"`,
      };
    case "codebuddy":
      return {
        id,
        label: "CodeBuddy",
        category: "cli",
        target: "Terminal",
        kind: "command",
        // CodeBuddy parses name and url after `--`, unlike the other CLIs.
        snippet: `codebuddy mcp add --scope user --transport http --header "Authorization: ${bearer}" -- champ ${url}`,
      };
    case "codex":
      return {
        id,
        label: "Codex",
        category: "cli",
        target: "~/.codex/config.toml",
        kind: "file",
        snippet: `[mcp_servers.champ]\nurl = "${url}"\nhttp_headers = { Authorization = "${bearer}" }`,
      };
    case "cursor":
      return {
        id,
        label: "Cursor",
        category: "ide",
        target: "~/.cursor/mcp.json",
        kind: "file",
        snippet: json({ mcpServers: { champ: { url, headers: { Authorization: bearer } } } }),
      };
    case "vscode":
      // .vscode/mcp.json is usually committed, so it must not hold the token.
      return {
        id,
        label: "VS Code",
        category: "ide",
        target: ".vscode/mcp.json",
        kind: "file",
        promptsForToken: true,
        snippet: json({
          inputs: [
            {
              type: "promptString",
              id: "champ-token",
              description: "CHAMP agent connector token",
              password: true,
            },
          ],
          servers: {
            champ: {
              type: "http",
              url,
              headers: { Authorization: "Bearer ${input:champ-token}" },
            },
          },
        }),
      };
    case "trae":
      return {
        id,
        label: "Trae",
        category: "ide",
        target: "Trae → Settings → MCP → Add Manually",
        kind: "file",
        snippet: json({ mcpServers: { champ: { url, headers: { Authorization: bearer } } } }),
      };
    case "windsurf":
      // Windsurf rebranded to Devin; its config uses url + transport, not serverUrl.
      return {
        id,
        label: "Windsurf (Devin)",
        category: "ide",
        target: "~/.config/devin/mcp_config.json",
        kind: "file",
        snippet: json({
          mcpServers: { champ: { url, transport: "http", headers: { Authorization: bearer } } },
        }),
      };
    case "cline":
      // Without an explicit type Cline falls back to legacy SSE.
      return {
        id,
        label: "Cline",
        category: "ide",
        target: "Cline → MCP Servers → Configure",
        kind: "file",
        snippet: json({
          mcpServers: {
            champ: { type: "streamableHttp", url, headers: { Authorization: bearer } },
          },
        }),
      };
    case "zed":
      return {
        id,
        label: "Zed",
        category: "ide",
        target: "Zed settings.json",
        kind: "file",
        snippet: json({ context_servers: { champ: { url, headers: { Authorization: bearer } } } }),
      };
    case "claude-desktop":
      // Claude Desktop config only launches local commands, so bridge with mcp-remote (Node.js).
      return {
        id,
        label: "Claude Desktop",
        category: "desktop",
        target: "claude_desktop_config.json",
        kind: "file",
        snippet: json({
          mcpServers: {
            champ: {
              command: "npx",
              args: ["-y", MCP_REMOTE_PACKAGE, url, "--header", "Authorization:${CHAMP_AUTH}"],
              env: { CHAMP_AUTH: bearer },
            },
          },
        }),
      };
    case "generic":
      // De facto standard shape for clients without a dedicated entry.
      return {
        id,
        label: "Generic JSON",
        category: "generic",
        target: "MCP config (JSON)",
        kind: "file",
        snippet: json({
          mcpServers: { champ: { type: "http", url, headers: { Authorization: bearer } } },
        }),
      };
  }
}

/** Hide the token in on-screen previews; the copied text keeps it. */
export function maskToken(snippet: string, token: string): string {
  return token ? snippet.split(token).join("••••••••") : snippet;
}
