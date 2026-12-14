import { useRef, useState, type ReactNode } from "react";
import { Check, Images, Pencil, X } from "lucide-react";
import TrainerPortrait from "./TrainerPortrait";
import "./TrainerBanner.css";

// Keep each landmark visible when a wide header crops the sky and foreground.
const focalHeight: Record<string, number> = {
  Default: 59,
  Kanto: 39,
  Johto: 28,
  Hoenn: 38,
  Sinnoh: 21,
  Unova: 35,
  Kalos: 26,
  Alola: 42,
  Galar: 40,
  Hisui: 18,
  Paldea: 25,
};
const regions = Object.keys(focalHeight);

function landscape(region: string) {
  return region === "Default"
    ? "/trainer-field.webp"
    : `/trainer-fields/${region.toLowerCase()}.webp`;
}

function savedRegion(key: string) {
  try {
    const value = localStorage.getItem(key);
    if (value && regions.includes(value)) return value;
  } catch {
    // Users with storage disabled can still choose a scene for this session.
  }
  return "Default";
}

export default function TrainerBanner({
  trainerId,
  name,
  children,
  onEdit,
}: {
  trainerId: string;
  name: string;
  children: ReactNode;
  onEdit: () => void;
}) {
  const key = "pokeverse:trainer-canvas:" + trainerId;
  const [region, setRegion] = useState(() => savedRegion(key));
  const [temporary, setTemporary] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);

  function choose(next: string) {
    setRegion(next);
    try {
      if (next === "Default") localStorage.removeItem(key);
      else localStorage.setItem(key, next);
      setTemporary(false);
    } catch {
      setTemporary(true);
    }
    dialog.current?.close();
  }

  return (
    <header
      className="profile-hero"
      style={{
        backgroundImage: `url("${landscape(region)}")`,
        backgroundPositionY: `${focalHeight[region]}%`,
      }}
    >
      <div className="profile-identity">
        {children}
        <div className="profile-banner-actions">
          <button onClick={onEdit}>
            <Pencil size={16} />
            Edit profile
          </button>
          <button
            className="canvas-trigger"
            aria-haspopup="dialog"
            aria-label={`Change canvas, current: ${region}`}
            onClick={() => dialog.current?.showModal()}
          >
            <Images size={16} />
            {region === "Default" ? "Canvas" : region}
          </button>
        </div>
        {temporary && (
          <p role="status">Couldn't save this canvas on this device.</p>
        )}
      </div>
      <TrainerPortrait trainerId={trainerId} name={name} />
      <dialog
        className="trainer-canvases"
        ref={dialog}
        aria-label="Trainer canvas"
      >
        <header>
          <h2>Trainer canvas · this device</h2>
          <button
            aria-label="Close canvas picker"
            onClick={() => dialog.current?.close()}
          >
            <X size={16} />
          </button>
        </header>
        <div className="canvas-gallery">
          {regions.map((option) => (
            <button
              key={option}
              aria-pressed={option === region}
              onClick={() => choose(option)}
            >
              <img src={landscape(option)} alt="" />
              <span>
                {option}
                {option === region && <Check size={16} />}
              </span>
            </button>
          ))}
        </div>
      </dialog>
    </header>
  );
}
