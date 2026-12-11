import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "@/i18n";
import {
  groupByKind,
  loadNotices,
  matchesQuery,
  type ResolvedComponent,
} from "@/lib/third-party-notices";

type LoadState =
  | { status: "loading" }
  | { status: "failed" }
  | { status: "ready"; components: ResolvedComponent[] };

function ComponentDetails({ component }: { component: ResolvedComponent }) {
  const { t } = useTranslation("third-party");
  return (
    <div className="space-y-2 px-3 pb-3 text-xs text-muted">
      {component.url && (
        <p className="select-text break-all">
          {t("fields.source")}: <span className="font-mono text-body">{component.url}</span>
        </p>
      )}
      {component.authors.length > 0 && (
        <p className="select-text">
          {t("fields.authors")}: <span className="text-body">{component.authors.join(", ")}</span>
        </p>
      )}
      {component.platforms && (
        <p>
          {t("fields.platforms")}: <span className="text-body">{component.platforms.join(", ")}</span>
        </p>
      )}
      {component.note && <p className="select-text text-body">{component.note}</p>}
      {component.texts.length === 0 && <p>{t("fields.noText")}</p>}
      {component.texts.map((text, index) => (
        <pre
          key={index}
          className="max-h-80 select-text overflow-auto whitespace-pre-wrap break-words rounded-md border border-rule bg-field p-3 font-mono text-[11px] leading-relaxed text-body"
        >
          {text}
        </pre>
      ))}
    </div>
  );
}

function ComponentEntry({ component }: { component: ResolvedComponent }) {
  const [open, setOpen] = useState(false);
  return (
    <details
      className="rounded-md border border-rule"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary className="flex cursor-pointer items-baseline gap-2 px-3 py-2 text-sm">
        <span className="font-medium text-heading">{component.name}</span>
        <span className="text-xs text-faint">{component.version}</span>
        <span className="ml-auto shrink-0 text-xs text-muted">{component.license}</span>
      </summary>
      {open && <ComponentDetails component={component} />}
    </details>
  );
}

export function ThirdPartyNoticesWindow() {
  const { t } = useTranslation("third-party");
  const [state, setState] = useState<LoadState>({ status: "loading" });
  const [query, setQuery] = useState("");

  useEffect(() => {
    let cancelled = false;
    loadNotices().then((components) => {
      if (cancelled) return;
      setState(components.length > 0 ? { status: "ready", components } : { status: "failed" });
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const components = state.status === "ready" ? state.components : [];
  const visible = useMemo(
    () => components.filter((component) => matchesQuery(component, query)),
    [components, query],
  );
  const groups = useMemo(() => groupByKind(visible), [visible]);

  return (
    <div className="flex h-screen flex-col bg-page font-sans text-body">
      <header className="space-y-3 border-b border-rule px-6 pb-4 pt-5">
        <div>
          <h1 className="text-base font-semibold text-heading">{t("title")}</h1>
          <p className="mt-1 text-sm leading-relaxed text-muted">{t("intro")}</p>
        </div>
        <input
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("searchPlaceholder")}
          aria-label={t("searchPlaceholder")}
          spellCheck={false}
          className="w-full rounded-md border border-rule-strong bg-transparent px-3 py-2 text-sm text-body outline-none focus:border-accent"
        />
        {state.status === "ready" && (
          <p className="text-xs text-faint">
            {t("shown", { shown: visible.length, total: components.length })}
          </p>
        )}
      </header>

      <main className="settings-scroll flex-1 space-y-6 overflow-y-auto px-6 py-5">
        {state.status === "loading" && <p className="text-sm text-muted">{t("loading")}</p>}
        {state.status === "failed" && <p className="text-sm text-danger">{t("loadFailed")}</p>}
        {state.status === "ready" && groups.length === 0 && (
          <p className="text-sm text-muted">{t("noMatches")}</p>
        )}
        {groups.map((group) => (
          <section key={group.kind} className="space-y-2">
            <h2 className="text-xs font-semibold uppercase tracking-wide text-faint">
              {t(`kinds.${group.kind}`)}
            </h2>
            <div className="space-y-1.5">
              {group.components.map((component) => (
                <ComponentEntry key={component.id} component={component} />
              ))}
            </div>
          </section>
        ))}
      </main>
    </div>
  );
}
