import { useEffect, useState } from "react";
import type { Scene } from "./bindings/Scene";
import type { Tabletop } from "./bindings/Tabletop";
import { cachedTableMap, preloadTableMap } from "./tabletopMaps";

type Displayed = {
  scene: Scene;
  view: Tabletop;
  image: HTMLImageElement | null;
};

/** Show cached scenes immediately; hide the old scene while a map decodes. */
export function useTableScene(
  view: Tabletop | null,
  scene: Scene | null,
  connected: boolean,
) {
  const [displayed, setDisplayed] = useState<Displayed | null>(null);
  const [error, setError] = useState(false);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let current = true;
    setError(false);
    if (!view || !scene) {
      setDisplayed(null);
      return () => {
        current = false;
      };
    }
    const hash = scene.settings.map?.hash;
    if (!hash) {
      setDisplayed({ scene, view, image: null });
      return () => {
        current = false;
      };
    }
    preloadTableMap(hash, true).then(
      (image) => {
        if (current) setDisplayed({ scene, view, image });
      },
      () => {
        if (current) setError(true);
      },
    );
    return () => {
      current = false;
    };
  }, [view, scene, attempt, connected]);
  const hash = scene?.settings.map?.hash;
  const cached = hash ? cachedTableMap(hash) : undefined;
  const current =
    view && scene && (!hash || cached)
      ? { scene, view, image: cached ?? null }
      : view &&
          scene &&
          displayed?.scene.id === scene.id &&
          displayed.scene.settings.map?.hash === hash
        ? { scene, view, image: displayed.image }
        : null;
  return {
    displayed: current,
    waiting: !!scene && !current,
    error,
    retry: () => setAttempt((n) => n + 1),
  };
}
