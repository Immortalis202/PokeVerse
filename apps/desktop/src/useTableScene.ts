import { useEffect, useState } from "react";
import type { Scene } from "./bindings/Scene";
import type { Tabletop } from "./bindings/Tabletop";
import { preloadTableMap } from "./tabletopMaps";

type Displayed = {
  scene: Scene;
  view: Tabletop;
  image: HTMLImageElement | null;
};

/** Hold the last complete scene while its replacement's map decodes. */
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
  const waiting =
    !!scene &&
    (!displayed ||
      displayed.scene.id !== scene.id ||
      displayed.scene.settings.map?.hash !== scene.settings.map?.hash);
  return {
    displayed: scene ? displayed : null,
    waiting,
    error,
    retry: () => setAttempt((n) => n + 1),
  };
}
