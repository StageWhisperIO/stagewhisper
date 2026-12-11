import license, { type Dependency } from "rollup-plugin-license";
import type { Plugin } from "vite";

const FRONTEND_NOTICES_FILE = "third-party/frontend.json";

function normalizeText(text: string): string {
  const unified = text.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "");
  return `${unified.replace(/^\n+/, "").replace(/\s+$/, "")}\n`;
}

function authorNames(dependency: Dependency): string[] {
  const people = [dependency.author, ...dependency.contributors];
  return Array.from(new Set(people.map((person) => person?.name?.trim() ?? "").filter(Boolean)));
}

function packageUrl(dependency: Dependency): string {
  return `https://www.npmjs.com/package/${dependency.name}/v/${dependency.version}`;
}

export function serializeFrontendNotices(dependencies: readonly Dependency[]): string {
  const texts: string[] = [];
  const indexByText = new Map<string, number>();
  const addText = (text: string): number => {
    const normalized = normalizeText(text);
    const existing = indexByText.get(normalized);
    if (existing !== undefined) return existing;
    texts.push(normalized);
    indexByText.set(normalized, texts.length - 1);
    return texts.length - 1;
  };
  const components = [...dependencies]
    .filter((dependency) => dependency.name)
    .sort(
      (left, right) =>
        (left.name ?? "").localeCompare(right.name ?? "") ||
        (left.version ?? "").localeCompare(right.version ?? ""),
    )
    .map((dependency) => ({
      name: dependency.name ?? "",
      version: dependency.version ?? "",
      license: dependency.license ?? "",
      kind: "frontend",
      url: packageUrl(dependency),
      authors: authorNames(dependency),
      notices: [dependency.licenseText, dependency.noticeText]
        .filter((text): text is string => Boolean(text?.trim()))
        .map(addText),
    }));
  return JSON.stringify({ components, texts });
}

export function thirdPartyNotices(): Plugin[] {
  let bundledDependencies: Dependency[] = [];
  const collector = license({
    thirdParty: {
      multipleVersions: true,
      output: (dependencies) => {
        bundledDependencies = dependencies;
      },
    },
  }) as Plugin;
  return [
    { ...collector, apply: "build" },
    {
      name: "stagewhisper-third-party-notices",
      apply: "build",
      generateBundle() {
        this.emitFile({
          type: "asset",
          fileName: FRONTEND_NOTICES_FILE,
          source: serializeFrontendNotices(bundledDependencies),
        });
      },
    },
  ];
}
