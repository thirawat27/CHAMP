import { describe, expect, it } from "vitest";
import { isValidElement, ReactElement, ReactNode } from "react";
import { formatBytes, formatModelSize } from "./utils/format";
import {
  hasPrimaryModifier,
  isEditableTarget,
  isHelpKey,
  shortcutHint,
  shortcutKeys,
  SHORTCUTS,
} from "./utils/shortcuts";
import { agentClientSetup, AGENT_CLIENT_IDS, maskToken } from "./utils/agentSnippets";
import { componentLabel, isBatchProgress } from "./utils/downloadProgress";
import { withInlineCode } from "./utils/inlineCode";
import {
  getDatabaseEngine,
  getDatabaseTool,
  normalizeSelection,
  PackagesConfig,
  PackageSelection,
  packagesForPlatform,
  selectionWithEngine,
  selectionWithTool,
} from "./types/services";
import { isValidAddonId, parseAddonPort, splitArgs } from "./types/addons";

// --- formatBytes / formatModelSize -------------------------------------------------

describe("formatBytes edge cases", () => {
  it("treats non-finite, zero, and negative input as 0 B", () => {
    for (const value of [NaN, Infinity, -Infinity, 0, -0, -1, -(1024 ** 3)]) {
      expect(formatBytes(value)).toBe("0 B");
    }
  });

  it("formats exact unit boundaries", () => {
    expect(formatBytes(1)).toBe("1 B");
    expect(formatBytes(1023)).toBe("1023 B");
    expect(formatBytes(1024)).toBe("1.0 KB");
    expect(formatBytes(1024 ** 2)).toBe("1.0 MB");
    expect(formatBytes(1024 ** 3)).toBe("1.0 GB");
    expect(formatBytes(1024 ** 4)).toBe("1.0 TB");
  });

  it("caps at TB for huge values", () => {
    expect(formatBytes(1024 ** 5)).toBe("1024.0 TB");
    expect(formatBytes(Number.MAX_SAFE_INTEGER)).toMatch(/ TB$/);
    expect(formatBytes(Number.MAX_VALUE)).toMatch(/ TB$/);
  });

  it("a value just under a unit rounds to the next unit", () => {
    expect(formatBytes(1024 ** 2 - 1)).toBe("1.0 MB");
    expect(formatBytes(1024 ** 3 - 1)).toBe("1.0 GB");
  });

  it("a fractional byte count below 1 still has a unit", () => {
    expect(formatBytes(0.5)).not.toContain("undefined");
  });

  it("formats model sizes in whole megabytes", () => {
    expect(formatModelSize(0)).toBe("0 MB");
    expect(formatModelSize(29 * 1024 * 1024)).toBe("29 MB");
    expect(formatModelSize(1.5 * 1024 * 1024)).toBe("2 MB");
  });
});

// --- shortcuts ---------------------------------------------------------------------

const key = (init: KeyboardEventInit) => new KeyboardEvent("keydown", init);

describe("shortcut handling across layouts", () => {
  it("excludes AltGr chords, which Windows reports as Ctrl+Alt", () => {
    expect(hasPrimaryModifier(key({ ctrlKey: true, altKey: true, key: "@" }))).toBe(false);
    expect(hasPrimaryModifier(key({ ctrlKey: true, metaKey: true }))).toBe(true);
    expect(hasPrimaryModifier(key({ shiftKey: true, altKey: true }))).toBe(false);
  });

  it("recognises the help key from its character or from Shift+Slash", () => {
    // German layout: "?" is Shift+ß (code Minus).
    expect(isHelpKey(key({ key: "?", code: "Minus", shiftKey: true }))).toBe(true);
    // Thai layout: Shift+/ produces "ฦ".
    expect(isHelpKey(key({ key: "ฦ", code: "Slash", shiftKey: true }))).toBe(true);
    // A bare slash, or Shift on another key, is not help.
    expect(isHelpKey(key({ key: "/", code: "Slash" }))).toBe(false);
    expect(isHelpKey(key({ key: "ฝ", code: "KeyS", shiftKey: true }))).toBe(false);
    expect(isHelpKey(key({}))).toBe(false);
  });

  it("uses physical codes for every shortcut, all distinct", () => {
    const codes = Object.values(SHORTCUTS).map((shortcut) => shortcut.code);
    expect(new Set(codes).size).toBe(codes.length);
    for (const code of codes) expect(code).toMatch(/^(Key[A-Z]|Comma)$/);
    expect(shortcutKeys("settings").endsWith(" ,")).toBe(true);
    expect(shortcutHint("settings").endsWith("+,")).toBe(true);
  });

  it("treats only real typing targets as editable", () => {
    expect(isEditableTarget(null)).toBe(false);
    expect(isEditableTarget(window)).toBe(false);
    expect(isEditableTarget(document)).toBe(false);
    expect(isEditableTarget(document.createElement("button"))).toBe(false);
    expect(isEditableTarget(document.createElement("input"))).toBe(true);
    expect(isEditableTarget(document.createElement("textarea"))).toBe(true);
    expect(isEditableTarget(document.createElement("select"))).toBe(true);
  });
});

// --- agent snippets ------------------------------------------------------------------

describe("agent snippets", () => {
  const url = "http://127.0.0.1:47823/mcp";
  const token = "a".repeat(64);

  it("every client snippet carries the url, and masking hides every copy of the token", () => {
    for (const id of AGENT_CLIENT_IDS) {
      const setup = agentClientSetup(id, url, token);
      expect(setup.snippet).toContain(url);
      const masked = maskToken(setup.snippet, token);
      expect(masked).not.toContain(token);
      expect(masked).toContain(url);
    }
  });

  it("JSON file snippets parse", () => {
    const snippets = AGENT_CLIENT_IDS.map((id) => agentClientSetup(id, url, token))
      .filter((setup) => setup.kind === "file" && setup.snippet.startsWith("{"))
      .map((setup) => setup.snippet);
    expect(snippets.length).toBeGreaterThan(0);
    for (const snippet of snippets) expect(() => JSON.parse(snippet)).not.toThrow();
  });

  it("masking with an empty token leaves the snippet unchanged", () => {
    expect(maskToken("abc", "")).toBe("abc");
    expect(maskToken("", "tok")).toBe("");
    expect(maskToken("toktok", "tok")).toBe("••••••••••••••••");
  });
});

// --- download progress ---------------------------------------------------------------

describe("download progress labels", () => {
  const t = { wizardAllComponents: "ทุกส่วน" };

  it("translates only the exact batch label", () => {
    expect(isBatchProgress({ componentDisplay: "All Components" })).toBe(true);
    expect(isBatchProgress({ componentDisplay: "all components" })).toBe(false);
    expect(isBatchProgress({ componentDisplay: " All Components" })).toBe(false);
    expect(componentLabel({ componentDisplay: "All Components" }, t)).toBe("ทุกส่วน");
    expect(componentLabel({ componentDisplay: "" }, t)).toBe("");
    expect(componentLabel({ componentDisplay: "PHP 8.5" }, t)).toBe("PHP 8.5");
  });
});

// --- inline code ---------------------------------------------------------------------

type Part = { code: boolean; text: string };

const parts = (node: ReactNode): Part[] =>
  (node as ReactElement<{ children: string }>[]).map((element) => {
    expect(isValidElement(element)).toBe(true);
    return { code: element.type === "code", text: element.props.children };
  });

describe("withInlineCode", () => {
  it("handles empty text and text without backticks", () => {
    expect(parts(withInlineCode(""))).toEqual([{ code: false, text: "" }]);
    expect(parts(withInlineCode("plain"))).toEqual([{ code: false, text: "plain" }]);
  });

  it("renders an empty code span for a doubled backtick", () => {
    expect(parts(withInlineCode("a``b"))).toEqual([
      { code: false, text: "a" },
      { code: true, text: "" },
      { code: false, text: "b" },
    ]);
  });

  it("alternates spans and keeps keys unique", () => {
    const node = withInlineCode("`a` and `b`") as ReactElement[];
    expect(parts(node).map((part) => part.code)).toEqual([false, true, false, true, false]);
    const keys = node.map((element) => element.key);
    expect(new Set(keys).size).toBe(keys.length);
  });

  it("an unmatched backtick turns the rest into code (authored text only)", () => {
    expect(parts(withInlineCode("run `php -v"))).toEqual([
      { code: false, text: "run " },
      { code: true, text: "php -v" },
    ]);
  });
});

// --- package selection -----------------------------------------------------------------

const pkg = (id: string, windowsX64 = "https://x/y.zip") => ({
  id,
  version: id,
  display_name: id,
  windowsX64,
  windowsArm64: "",
  linuxX64: "",
  linuxArm64: "",
  macOSX64: "",
  macOSArm64: "",
  eol: false,
  lts: false,
  recommended: false,
});

const tool = (id: string) => ({
  id,
  version: "1",
  display_name: id,
  url: "",
  eol: false,
  lts: false,
  recommended: false,
});

describe("package selection helpers", () => {
  const packages: PackagesConfig = {
    php: [pkg("php-8.5"), pkg("php-8.4")],
    mysql: [pkg("mysql-8.4", "   ")],
    postgresql: [],
    phpmyadmin: [tool("phpmyadmin-5"), tool("adminer-5")],
  };
  const selection: PackageSelection = {
    php: "php-9.0",
    mysql: "mysql-8.4",
    postgresql: "postgresql-17",
    phpmyadmin: "",
    database_engine: "postgresql",
  };

  it("treats whitespace-only URLs and unknown platforms as no download", () => {
    expect(packagesForPlatform(packages.mysql, "windowsX64")).toEqual([]);
    expect(packagesForPlatform(packages.php, "")).toEqual([]);
    expect(packagesForPlatform(packages.php, "__proto__")).toEqual([]);
  });

  it("moves unknown ids to the first entry and keeps ids when the list is empty", () => {
    const normalized = normalizeSelection(selection, packages, "windowsX64");
    expect(normalized.php).toBe("php-8.5");
    // No mysql package downloads here and no postgresql at all: ids are kept.
    expect(normalized.mysql).toBe("mysql-8.4");
    expect(normalized.postgresql).toBe("postgresql-17");
    expect(normalized.phpmyadmin).toBe("phpmyadmin-5");
    expect(normalized.database_engine).toBe("postgresql");
  });

  it("reads engine and tool from old and odd selections", () => {
    expect(getDatabaseEngine(undefined)).toBe("mysql");
    expect(getDatabaseEngine(null)).toBe("mysql");
    expect(getDatabaseEngine({ phpmyadmin: "adminer-5" })).toBe("postgresql");
    expect(getDatabaseEngine({ phpmyadmin: "adminer-5", database_engine: "mysql" })).toBe("mysql");
    expect(getDatabaseEngine({ phpmyadmin: "", database_engine: "MySQL" })).toBe("mysql");
    expect(getDatabaseEngine({ phpmyadmin: "", database_engine: "sqlite" })).toBe("mysql");
    expect(getDatabaseTool({ phpmyadmin: "Adminer-5" })).toBe("phpmyadmin");
  });

  it("never pairs phpMyAdmin with PostgreSQL when Adminer exists", () => {
    const start: PackageSelection = { ...selection, phpmyadmin: "phpmyadmin-5" };
    const next = selectionWithEngine(start, "postgresql", packages.phpmyadmin);
    expect(next.phpmyadmin).toBe("adminer-5");
    // Choosing phpMyAdmin while PostgreSQL is active is ignored.
    expect(selectionWithTool(next, "phpmyadmin", packages.phpmyadmin)).toBe(next);
    // A tool missing from the catalog is ignored.
    expect(selectionWithTool(next, "adminer", [])).toBe(next);
  });
});

// --- add-on helpers ------------------------------------------------------------------

describe("parseAddonPort", () => {
  it("accepts 1024-65535 written as plain digits", () => {
    expect(parseAddonPort("1024")).toBe(1024);
    expect(parseAddonPort("65535")).toBe(65535);
    expect(parseAddonPort(" 8080\n")).toBe(8080);
    expect(parseAddonPort("01024")).toBe(1024);
  });

  it("rejects everything else", () => {
    for (const value of [
      "",
      " ",
      "1023",
      "0",
      "65536",
      "99999",
      "123456",
      "-8080",
      "+8080",
      "8080.0",
      "1e4",
      "0x1F90",
      "8080abc",
      "80 80",
      "８０８０",
      "٨٠٨٠",
    ]) {
      expect({ value, port: parseAddonPort(value) }).toEqual({ value, port: null });
    }
  });
});

describe("isValidAddonId matches the backend's valid_id", () => {
  it("accepts the same ids", () => {
    for (const id of ["a", "a1", "a--b", "my-s3", "a".repeat(32)]) {
      expect({ id, valid: isValidAddonId(id) }).toEqual({ id, valid: true });
    }
  });

  it("rejects the same ids", () => {
    for (const id of [
      "",
      "-",
      "a-",
      "-a",
      "1a",
      "A",
      "aB",
      "a_b",
      "a.b",
      "a b",
      "é",
      "a/b",
      "ａ",
      "a".repeat(33),
      "a\n",
    ]) {
      expect({ id, valid: isValidAddonId(id) }).toEqual({ id, valid: false });
    }
  });
});

describe("splitArgs", () => {
  it("splits on any whitespace and drops empty input", () => {
    expect(splitArgs("")).toEqual([]);
    expect(splitArgs("   \t\n ")).toEqual([]);
    expect(splitArgs("a\tb\nc  d")).toEqual(["a", "b", "c", "d"]);
    expect(splitArgs("artisan queue:work --tries=3")).toEqual([
      "artisan",
      "queue:work",
      "--tries=3",
    ]);
  });

  it("groups whole quoted words, keeping the other quote kind inside", () => {
    expect(splitArgs(`"a b" 'c d'`)).toEqual(["a b", "c d"]);
    expect(splitArgs(`"it's" 'say "hi"'`)).toEqual(["it's", 'say "hi"']);
    expect(splitArgs(`"" ''`)).toEqual(["", ""]);
    expect(splitArgs(`--dir {data_dir} --port={port}`)).toEqual([
      "--dir",
      "{data_dir}",
      "--port={port}",
    ]);
  });

  it("keeps an unterminated quote as a literal character", () => {
    expect(splitArgs(`"abc def`)).toEqual([`"abc`, "def"]);
  });

  it('a quote inside a word groups with it (--dir="My Data")', () => {
    expect(splitArgs(`--dir="C:\\My Data" -v`)).toEqual(["--dir=C:\\My Data", "-v"]);
  });

  it("adjacent quoted and bare parts form one argument", () => {
    expect(splitArgs(`a"b c"`)).toEqual(["ab c"]);
  });
});
