import { battleEventDescription } from "./battleHpVisibility";
import { useEffect, useRef, useState } from "react";
import { MAX_ANIMATED_DICE, type DicePresentation } from "./dicePresentation";
import "./diceOverlay.css";
import DiceResults from "./DiceResults";

type Props = { rolls: DicePresentation[]; dismiss: () => void; label?: string };
export default function DiceOverlay({ rolls, dismiss, label }: Props) {
  const roll = rolls[0];
  return roll ? (
    <DiceRoll
      key={`${roll.sequence}:${roll.command_id}`}
      roll={roll}
      queued={rolls.length - 1}
      dismiss={dismiss}
      label={label}
    />
  ) : null;
}
function DiceRoll({
  roll,
  queued,
  dismiss,
  label = "Server-confirmed dice roll",
}: {
  roll: DicePresentation;
  queued: number;
  dismiss: () => void;
  label?: string;
}) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [readingFaces, setReadingFaces] = useState(false);
  const [reduced, setReduced] = useState(
    () => window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  const [status, setStatus] = useState<"rolling" | "complete" | "failed">(
    "rolling",
  );
  useEffect(() => {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const change = () => setReduced(media.matches);
    media.addEventListener("change", change);
    return () => media.removeEventListener("change", change);
  }, []);
  useEffect(() => {
    if (reduced) return;
    const handler = (event: MessageEvent) => {
      if (
        event.source !== frame.current?.contentWindow ||
        event.origin !== location.origin
      )
        return;
      if (event.data?.type === "pokeverse-dice-ready")
        frame.current?.contentWindow?.postMessage(
          { type: "pokeverse-dice-start", dice: roll.dice, color: roll.color },
          location.origin,
        );
      if (event.data?.type === "pokeverse-dice-complete") setStatus("complete");
      if (event.data?.type === "pokeverse-dice-failed") setStatus("failed");
    };
    window.addEventListener("message", handler);
    const timeout = setTimeout(
      () => setStatus((s) => (s === "rolling" ? "failed" : s)),
      10000,
    );
    return () => {
      window.removeEventListener("message", handler);
      clearTimeout(timeout);
    };
  }, [roll, reduced]);
  useEffect(() => {
    if (readingFaces || (!reduced && status === "rolling")) return;
    const timeout = setTimeout(dismiss, 3000);
    return () => clearTimeout(timeout);
  }, [status, reduced, dismiss, readingFaces]);
  return (
    <aside className="dice-overlay" aria-label={label}>
      {!reduced && status !== "failed" && (
        <iframe
          ref={frame}
          src="./dice-renderer.html"
          title="3D dice animation"
          aria-hidden="true"
          tabIndex={-1}
        />
      )}
      <div
        className="dice-hud"
        onPointerEnter={() => setReadingFaces(true)}
        onPointerLeave={(event) =>
          setReadingFaces(event.currentTarget.contains(document.activeElement))
        }
        onFocusCapture={() => setReadingFaces(true)}
        onBlurCapture={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget))
            setReadingFaces(event.currentTarget.matches(":hover"));
        }}
      >
        <header>
          <span
            className="dice-player-color"
            style={{ background: roll.color }}
          />
          <strong>{roll.playerName}</strong>
          <span>{roll.dice.length} D6</span>
          <button type="button" onClick={dismiss}>
            {status === "rolling" && !reduced ? "Skip animation" : "Dismiss"}
          </button>
        </header>
        <p className="dice-description">
          {battleEventDescription(roll.description)}
        </p>
        <DiceResults dice={roll.dice} />
        {roll.dice.length > MAX_ANIMATED_DICE && (
          <>
            <small>
              3D preview limited to {MAX_ANIMATED_DICE} of {roll.dice.length}{" "}
              dice.
            </small>
          </>
        )}
        {status === "failed" && (
          <small>3D animation unavailable. Recorded faces are unchanged.</small>
        )}
        {reduced && <small>Reduced motion: showing recorded faces.</small>}
        {queued > 0 && (
          <small>
            {queued} more roll{queued === 1 ? "" : "s"} queued
          </small>
        )}
      </div>
    </aside>
  );
}
