import { useState } from "react";
import { api, errorOf } from "./api";
import type { Campaign } from "./bindings/Campaign";
import type { Event } from "./bindings/Event";
import DiceResults from "./DiceResults";

export default function TrainerRollHistory({
  campaign,
  connected,
}: {
  campaign: Campaign;
  connected: boolean;
}) {
  const [older, setOlder] = useState<Event[]>();
  const [before, setBefore] = useState<number>();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const cursor = before ?? campaign.history_start;
  const checks = [...(older ?? campaign.events)]
    .filter((e) => e.trainer_roll)
    .reverse();
  async function more() {
    setLoading(true);
    setError("");
    try {
      const page = await api.campaignHistory(cursor, 100);
      setOlder(page.events);
      setBefore(page.first_position);
    } catch (e) {
      setError(errorOf(e).message);
    } finally {
      setLoading(false);
    }
  }
  return (
    <details className="card">
      <summary>Trainer rolls · {checks.length} shown</summary>
      {!checks.length && (
        <p className="muted">No recorded checks in the loaded events.</p>
      )}
      {checks.map((e) => (
        <details key={e.sequence}>
          <summary>
            #{e.sequence} · {e.description} · Sum{" "}
            {e.dice.reduce((sum, n) => sum + n, 0)}
          </summary>
          <DiceResults dice={e.dice} />
        </details>
      ))}
      {older && (
        <button
          disabled={loading}
          onClick={() => {
            setOlder(undefined);
            setBefore(undefined);
            setError("");
          }}
        >
          Back to latest
        </button>
      )}
      {cursor > 0 && (
        <button disabled={!connected || loading} onClick={more}>
          {connected ? "Check earlier events" : "Connect for earlier events"}
        </button>
      )}
      {error && <p role="alert">{error}</p>}
    </details>
  );
}
