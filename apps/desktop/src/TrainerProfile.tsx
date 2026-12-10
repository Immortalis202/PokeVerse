import { useId, useState, type ReactNode } from "react";
import { ArrowRight, Pencil, ShieldCheck, UserRound } from "lucide-react";
import type { Sheet } from "./bindings/Sheet";
import type { Catalog } from "./catalog";
import { attributes } from "./catalog";
import "./TrainerProfile.css";

const tabs = ["Overview", "Pokémon", "Bag", "Notes", "Training"] as const;
type Tab = (typeof tabs)[number];

function Ratings({ values }: { values: [string, number][] }) {
  return (
    <dl className="profile-ratings">
      {values.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>
            <span className="profile-dots" aria-hidden="true">
              {Array.from({ length: 5 }, (_, i) => (
                <span key={i} className={i < value ? "filled" : ""} />
              ))}
            </span>
            <strong>{value}</strong>
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Resource({
  label,
  value,
  max,
}: {
  label: string;
  value: number;
  max: number;
}) {
  return (
    <div className="profile-resource">
      <span className="muted">{label}</span>
      <p>
        <strong>{value}</strong> / {max}
      </p>
      <progress
        aria-label={label}
        value={Math.max(0, Math.min(value, max))}
        max={Math.max(1, max)}
      />
    </div>
  );
}

export default function TrainerProfile({
  trainer,
  pokemon,
  catalog,
  onEdit,
  onPokemon,
  training,
  children,
}: {
  trainer: Sheet;
  pokemon: Sheet[];
  catalog: Catalog;
  onEdit: () => void;
  onPokemon: (sheet: Sheet) => void;
  training: ReactNode;
  children: ReactNode;
}) {
  const [tab, setTab] = useState<Tab>("Overview");
  const id = useId();
  const build = trainer.workflow;
  const skills = Object.entries(trainer.skills).filter(
    (entry): entry is [string, number] =>
      typeof entry[1] === "number" && entry[1] > 0,
  );
  const inventory = Object.entries(trainer.inventory).filter(
    (entry): entry is [string, number] =>
      typeof entry[1] === "number" && entry[1] > 0,
  );
  return (
    <section
      className="trainer-profile"
      aria-label={`${trainer.name} character profile`}
    >
      <header className="profile-hero">
        <div className="profile-portrait" aria-hidden="true">
          <UserRound size={42} />
        </div>
        <div className="profile-identity">
          <p className="eyebrow">Player character</p>
          <h2>{trainer.name}</h2>
          <div className="profile-meta">
            <span className="pill">{trainer.rank}</span>
            {build?.age && <span>{build.age}</span>}
            {trainer.nature && <span>{trainer.nature} nature</span>}
            {trainer.archived && <span>Archived</span>}
          </div>
          <p className="muted">Personal character · saved on this device</p>
        </div>
        <button onClick={onEdit}>
          <Pencil size={16} />
          Edit profile
        </button>
      </header>
      <div
        className="profile-tabs"
        role="tablist"
        aria-label="Trainer profile sections"
      >
        {tabs.map((name) => (
          <button
            key={name}
            id={`${id}-${name}-tab`}
            role="tab"
            aria-selected={tab === name}
            aria-controls={`${id}-${name}-panel`}
            onClick={() => setTab(name)}
          >
            {name}
            {name === "Pokémon" && <span>{pokemon.length}</span>}
          </button>
        ))}
      </div>
      {tabs.map((name) => (
        <div
          key={name}
          id={`${id}-${name}-panel`}
          role="tabpanel"
          aria-labelledby={`${id}-${name}-tab`}
          hidden={tab !== name}
        >
          {name === "Overview" && (
            <div className="profile-columns">
              <div className="profile-stack">
                <section className="panel">
                  <h3>Resources</h3>
                  <div className="profile-resources">
                    <Resource
                      label="Health"
                      value={trainer.hp}
                      max={trainer.max_hp}
                    />
                    {build ? (
                      <Resource
                        label="Will"
                        value={build.will}
                        max={build.max_will}
                      />
                    ) : (
                      <p className="muted">
                        Will unavailable for this legacy sheet.
                      </p>
                    )}
                  </div>
                  <div className="profile-conditions">
                    {trainer.conditions.length ? (
                      trainer.conditions.map((condition) => (
                        <span className="pill" key={condition}>
                          {condition}
                        </span>
                      ))
                    ) : (
                      <span className="profile-healthy">
                        <ShieldCheck size={15} />
                        No active conditions
                      </span>
                    )}
                  </div>
                </section>
                <section className="panel">
                  <h3>Attributes & socials</h3>
                  <div className="profile-attributes">
                    <div>
                      <h4>Attributes</h4>
                      <Ratings
                        values={attributes.map((a) => [
                          a,
                          trainer.stats[a] ?? 0,
                        ])}
                      />
                    </div>
                    <div>
                      <h4>Socials</h4>
                      {build ? (
                        <Ratings
                          values={[
                            "Tough",
                            "Cool",
                            "Beauty",
                            "Cute",
                            "Clever",
                          ].map((a) => [a, build.socials[a] ?? 0])}
                        />
                      ) : (
                        <p className="muted">
                          Socials unavailable for this legacy sheet.
                        </p>
                      )}
                    </div>
                  </div>
                </section>
                <section className="panel">
                  <h3>Skills</h3>
                  {skills.length ? (
                    <Ratings values={skills} />
                  ) : (
                    <p className="muted">No trained skills recorded.</p>
                  )}
                </section>
              </div>
              <div className="profile-stack">
                <section className="panel">
                  <div className="section-head">
                    <h3>Your Pokémon</h3>
                    <span className="muted">{pokemon.length} companions</span>
                  </div>
                  {pokemon.slice(0, 3).map((p) => {
                    const species = catalog.species.find(
                      (s) => s.AppId === p.species_id,
                    );
                    return (
                      <button
                        className="profile-companion"
                        key={p.id}
                        onClick={() => onPokemon(p)}
                      >
                        {species?.Image && (
                          <img
                            src={`/sprites/${species.Image}`}
                            alt=""
                            onError={(e) => {
                              e.currentTarget.style.visibility = "hidden";
                            }}
                          />
                        )}
                        <span>
                          <strong>{p.name}</strong>
                          <small>
                            {species?.Name ?? "Unknown species"} · {p.rank}
                            {p.archived ? " · Archived" : ""}
                          </small>
                        </span>
                        <small>
                          {p.hp}/{p.max_hp} HP
                        </small>
                      </button>
                    );
                  })}
                  {!pokemon.length && (
                    <p className="muted">
                      Add your first companion in the Pokémon tab.
                    </p>
                  )}
                  <button
                    className="profile-wide"
                    onClick={() => setTab("Pokémon")}
                  >
                    View squad <ArrowRight size={16} />
                  </button>
                </section>
                <section className="panel">
                  <h3>Training Points</h3>
                  <p className="profile-point-balance">
                    {build?.training_points ?? 0} <span>TP available</span>
                  </p>
                  <p className="muted">
                    Your trainer’s pool, ready to distribute to Pokémon.
                  </p>
                  <button
                    className="primary profile-wide"
                    onClick={() => setTab("Training")}
                  >
                    Distribute points <ArrowRight size={16} />
                  </button>
                </section>
              </div>
            </div>
          )}
          {name === "Pokémon" && children}
          {name === "Bag" && (
            <section className="panel">
              <div className="section-head">
                <h3>Bag</h3>
                <button onClick={onEdit}>Manage inventory</button>
              </div>
              {inventory.length ? (
                <dl className="profile-inventory">
                  {inventory.map(([item, quantity]) => (
                    <div key={item}>
                      <dt>{item}</dt>
                      <dd>× {quantity}</dd>
                    </div>
                  ))}
                </dl>
              ) : (
                <p className="muted">No items recorded.</p>
              )}
            </section>
          )}
          {name === "Notes" && (
            <section className="panel">
              <div className="section-head">
                <h3>Character notes</h3>
                <button onClick={onEdit}>Edit notes</button>
              </div>
              <p className="profile-notes">
                {trainer.notes || "No character notes yet."}
              </p>
            </section>
          )}
          {name === "Training" && training}
        </div>
      ))}
    </section>
  );
}
