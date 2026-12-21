import { useEffect, useState } from "react";
import { api } from "./api";

/** Poll the current room only while its tabletop is open and connected. */
export function useTablePresence(campaignId: string, connected: boolean): string[] {
  const [players, setPlayers] = useState<string[]>([]);

  useEffect(() => {
    setPlayers([]);
    if (!campaignId || !connected) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try {
        const result = await api.tablePresence(campaignId);
        if (active) setPlayers(result);
      } catch {
        if (active) setPlayers([]);
      } finally {
        if (active) timer = setTimeout(poll, 15_000);
      }
    };
    void poll();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [campaignId, connected]);

  return players;
}
