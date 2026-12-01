import { describe, expect, it } from "vitest";
import {
  AGENT_CLIENT_GROUPS,
  AGENT_CLIENT_IDS,
  agentClientSetup,
  maskToken,
} from "./agentSnippets";

const URL = "http://127.0.0.1:47823/mcp";
const TOKEN = "abc123";

describe("agentClientSetup", () => {
  it("includes the endpoint for every client", () => {
    for (const id of AGENT_CLIENT_IDS) {
      expect(agentClientSetup(id, URL, TOKEN).snippet).toContain(URL);
    }
  });

  it("includes the token for clients that do not prompt for it", () => {
    const clients = AGENT_CLIENT_IDS.filter(
      (id) => !agentClientSetup(id, URL, TOKEN).promptsForToken
    );
    for (const id of clients) {
      expect(agentClientSetup(id, URL, TOKEN).snippet).toContain(`Bearer ${TOKEN}`);
    }
  });

  it("prompts for the token only in the commonly committed VS Code config", () => {
    const prompting = AGENT_CLIENT_IDS.filter(
      (id) => agentClientSetup(id, URL, TOKEN).promptsForToken
    );
    expect(prompting).toEqual(["vscode"]);
    const setup = agentClientSetup("vscode", URL, TOKEN);
    const config = JSON.parse(setup.snippet);
    expect(config.inputs[0]).toMatchObject({ id: "champ-token", password: true });
    expect(config.servers.champ.headers.Authorization).toBe("Bearer ${input:champ-token}");
  });

  it("pins the mcp-remote bridge to an exact version", () => {
    const args: string[] = JSON.parse(agentClientSetup("claude-desktop", URL, TOKEN).snippet)
      .mcpServers.champ.args;
    expect(args.find((arg) => arg.startsWith("mcp-remote"))).toMatch(/^mcp-remote@\d+\.\d+\.\d+$/);
  });

  it("adds Claude Code at user scope so every project sees CHAMP", () => {
    expect(agentClientSetup("claude-code", URL, TOKEN).snippet).toBe(
      `claude mcp add --transport http --scope user champ ${URL} --header "Authorization: Bearer ${TOKEN}"`
    );
  });

  it("adds Gemini CLI and iFlow at user scope over HTTP", () => {
    for (const [id, bin] of [
      ["gemini-cli", "gemini"],
      ["iflow", "iflow"],
    ] as const) {
      const setup = agentClientSetup(id, URL, TOKEN);
      expect(setup.kind).toBe("command");
      expect(setup.snippet).toBe(
        `${bin} mcp add --transport http --scope user champ ${URL} --header "Authorization: Bearer ${TOKEN}"`
      );
    }
  });

  it("sets Qwen Code up through settings.json so Desktop needs no CLI", () => {
    const setup = agentClientSetup("qwen-code", URL, TOKEN);
    expect(setup.kind).toBe("file");
    const config = JSON.parse(setup.snippet);
    expect(config.mcpServers.champ).toMatchObject({
      httpUrl: URL,
      headers: { Authorization: `Bearer ${TOKEN}` },
    });
  });

  it("adds CodeBuddy with its -- separator before name and url", () => {
    const setup = agentClientSetup("codebuddy", URL, TOKEN);
    expect(setup.kind).toBe("command");
    expect(setup.snippet).toBe(
      `codebuddy mcp add --scope user --transport http --header "Authorization: Bearer ${TOKEN}" -- champ ${URL}`
    );
  });

  it("produces valid JSON for JSON-based clients", () => {
    const jsonClients = AGENT_CLIENT_IDS.filter(
      (id) => agentClientSetup(id, URL, TOKEN).kind === "file" && id !== "codex"
    );
    for (const id of jsonClients) {
      expect(() => JSON.parse(agentClientSetup(id, URL, TOKEN).snippet)).not.toThrow();
    }
    expect(JSON.parse(agentClientSetup("vscode", URL, TOKEN).snippet).servers.champ.type).toBe(
      "http"
    );
  });

  it("uses each client's own config keys", () => {
    const zed = JSON.parse(agentClientSetup("zed", URL, TOKEN).snippet);
    expect(zed.context_servers.champ).toMatchObject({
      url: URL,
      headers: { Authorization: `Bearer ${TOKEN}` },
    });
    const cline = JSON.parse(agentClientSetup("cline", URL, TOKEN).snippet);
    expect(cline.mcpServers.champ.type).toBe("streamableHttp");
    const windsurf = JSON.parse(agentClientSetup("windsurf", URL, TOKEN).snippet);
    expect(windsurf.mcpServers.champ.transport).toBe("http");
    const trae = JSON.parse(agentClientSetup("trae", URL, TOKEN).snippet);
    expect(trae.mcpServers.champ.url).toBe(URL);
    const generic = JSON.parse(agentClientSetup("generic", URL, TOKEN).snippet);
    expect(generic.mcpServers.champ.type).toBe("http");
  });

  it("masks every occurrence of the token", () => {
    const masked = maskToken(agentClientSetup("claude-desktop", URL, TOKEN).snippet, TOKEN);
    expect(masked).not.toContain(TOKEN);
    expect(maskToken("no token", "")).toBe("no token");
  });
});

describe("AGENT_CLIENT_GROUPS", () => {
  it("covers every client exactly once", () => {
    const grouped = AGENT_CLIENT_GROUPS.flatMap((group) => group.clients);
    expect(grouped).toHaveLength(AGENT_CLIENT_IDS.length);
    expect(new Set(grouped)).toEqual(new Set(AGENT_CLIENT_IDS));
    expect(new Set(grouped).size).toBe(grouped.length);
  });

  it("labels each setup with its group's category", () => {
    for (const group of AGENT_CLIENT_GROUPS) {
      for (const id of group.clients) {
        expect(agentClientSetup(id, URL, TOKEN).category).toBe(group.category);
      }
    }
  });
});
