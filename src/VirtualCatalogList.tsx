import {
  useLayoutEffect,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import type { CatalogSummary } from "./catalog";

export default function VirtualCatalogList({
  entries,
  species,
  scrollRef,
  renderEntry,
  compact = false,
}: {
  entries: CatalogSummary[];
  species: boolean;
  scrollRef: RefObject<HTMLDivElement | null>;
  renderEntry: (entry: CatalogSummary) => ReactNode;
  compact?: boolean;
}) {
  const [viewport, setViewport] = useState({ width: 300, height: 500, top: 0 });
  useLayoutEffect(() => {
    const pane = scrollRef.current;
    if (!pane) return;
    const measure = () => {
      if (pane.clientWidth)
        setViewport({
          width: pane.clientWidth,
          height: pane.clientHeight,
          top: pane.scrollTop,
        });
    };
    const observer = new ResizeObserver(measure);
    observer.observe(pane);
    pane.addEventListener("scroll", measure, { passive: true });
    measure();
    return () => {
      observer.disconnect();
      pane.removeEventListener("scroll", measure);
    };
  }, [scrollRef]);
  const columns = species ? 3 : 1;
  const rowHeight = species
    ? (viewport.width - 48) / 3 + 8
    : compact
      ? 72
      : 100;
  const rows = Math.ceil(entries.length / columns);
  const firstRow = Math.max(0, Math.floor(viewport.top / rowHeight) - 3);
  const lastRow = Math.min(
    rows,
    Math.ceil((viewport.top + viewport.height) / rowHeight) + 3,
  );
  const start = firstRow * columns;
  return (
    <div
      style={{ height: rows * rowHeight, position: "relative" }}
      onKeyDown={(event) => {
        const target = (event.target as HTMLElement).closest<HTMLElement>(
          "[data-catalog-index]",
        );
        if (
          !target ||
          ![
            "ArrowLeft",
            "ArrowRight",
            "ArrowUp",
            "ArrowDown",
            "Home",
            "End",
          ].includes(event.key)
        )
          return;
        const current = Number(target.dataset.catalogIndex);
        const delta = {
          ArrowLeft: -1,
          ArrowRight: 1,
          ArrowUp: -columns,
          ArrowDown: columns,
        }[event.key];
        const next = Math.max(
          0,
          Math.min(
            entries.length - 1,
            event.key === "Home"
              ? 0
              : event.key === "End"
                ? entries.length - 1
                : current + (delta ?? 0),
          ),
        );
        event.preventDefault();
        const pane = scrollRef.current;
        if (!pane) return;
        const top = Math.floor(next / columns) * rowHeight;
        if (
          top < pane.scrollTop ||
          top + rowHeight > pane.scrollTop + pane.clientHeight
        )
          pane.scrollTop = top;
        setViewport((previous) => ({ ...previous, top: pane.scrollTop }));
        requestAnimationFrame(() =>
          pane
            .querySelector<HTMLButtonElement>(
              `[data-catalog-index="${next}"] button`,
            )
            ?.focus({ preventScroll: true }),
        );
      }}
    >
      <div
        style={{
          position: "absolute",
          top: firstRow * rowHeight,
          left: 16,
          right: 16,
          display: "grid",
          gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
          gridAutoRows: rowHeight - 8,
          gap: 8,
        }}
      >
        {entries.slice(start, lastRow * columns).map((entry, index) => (
          <div
            key={entry.AppId}
            data-catalog-index={start + index}
            style={{ minWidth: 0, minHeight: 0 }}
          >
            {renderEntry(entry)}
          </div>
        ))}
      </div>
    </div>
  );
}
