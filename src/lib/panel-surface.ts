import { isWindows } from "./platform";

export const barSurface = `panel-surface ring-1 ring-inset ring-white/10 ${
  isWindows ? "my-[6px] h-[36px] rounded-full" : "h-full rounded-[22px]"
}`;

export const sessionSurface = `panel-surface ring-1 ring-inset ring-white/10 ${
  isWindows ? "rounded-xl" : "rounded-[calc(12px/var(--panel-zoom,1))]"
}`;

export function panelZoom(outerWidth: number, innerWidth: number): number {
  return outerWidth > 0 && innerWidth > 0 ? Math.max(outerWidth / innerWidth, 1) : 1;
}

export function followPanelZoom() {
  const measure = () => {
    const zoom = panelZoom(window.outerWidth, window.innerWidth);
    document.documentElement.style.setProperty("--panel-zoom", zoom.toFixed(2));
  };
  measure();
  window.addEventListener("resize", measure);
}
