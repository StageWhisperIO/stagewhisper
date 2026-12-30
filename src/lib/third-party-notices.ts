export type ComponentKind = "bundled" | "model" | "frontend" | "rust";

export interface NoticeComponent {
  name: string;
  version: string;
  license: string;
  kind: ComponentKind;
  url: string;
  authors: string[];
  platforms?: string[];
  note?: string;
  notices: number[];
}

export interface NoticesFile {
  components: NoticeComponent[];
  texts: string[];
}

export interface ResolvedComponent extends Omit<NoticeComponent, "notices"> {
  id: string;
  texts: string[];
}

export interface ComponentGroup {
  kind: ComponentKind;
  components: ResolvedComponent[];
}

export const NOTICE_SOURCES = ["/third-party/notices.json", "/third-party/frontend.json"] as const;

export const KIND_ORDER: readonly ComponentKind[] = ["bundled", "model", "frontend", "rust"];

type Fetcher = (path: string) => Promise<Pick<Response, "ok" | "json">>;

export function resolveComponents(file: NoticesFile): ResolvedComponent[] {
  return file.components.map(({ notices, ...component }) => ({
    ...component,
    id: `${component.kind}:${component.name}@${component.version}`,
    texts: notices
      .map((index) => file.texts[index])
      .filter((text): text is string => typeof text === "string"),
  }));
}

async function loadSource(path: string, fetcher: Fetcher): Promise<ResolvedComponent[]> {
  try {
    const response = await fetcher(path);
    if (!response.ok) return [];
    return resolveComponents((await response.json()) as NoticesFile);
  } catch {
    return [];
  }
}

export async function loadNotices(
  fetcher: Fetcher = (path) => fetch(path),
): Promise<ResolvedComponent[]> {
  const sources = await Promise.all(NOTICE_SOURCES.map((path) => loadSource(path, fetcher)));
  return sources.flat();
}

export function matchesQuery(component: ResolvedComponent, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return [component.name, component.version, component.license]
    .some((field) => field.toLowerCase().includes(needle));
}

export function groupByKind(components: readonly ResolvedComponent[]): ComponentGroup[] {
  return KIND_ORDER.map((kind) => ({
    kind,
    components: components
      .filter((component) => component.kind === kind)
      .sort(
        (left, right) =>
          left.name.localeCompare(right.name) || left.version.localeCompare(right.version),
      ),
  })).filter((group) => group.components.length > 0);
}
