import PokemonDetails from "./PokemonDetails";
import { Ratings, Resource } from "./ProfileStats";
import { useId, useState, type ReactNode } from "react";
import { ArrowRight, ShieldCheck, Plus, Wallet } from "lucide-react";
import type { Sheet } from "./bindings/Sheet";
import type { Catalog } from "./catalog";
import { attributes, ranks } from "./catalog";
import TrainerBanner from "./TrainerBanner";
import { Sprite } from "./CatalogVisuals";
import { skills } from "./skills";
import TrainerDice from "./TrainerDice";
import "./TrainerProfile.css";

const tabs = ["Overview", "Pokémon", "Bag", "Notes", "Training"] as const;
type Tab = (typeof tabs)[number];

export default function TrainerProfile({
  trainer,
  pokemon,
  catalog,
  onEdit,
  onPokemon,
  onPointsSaved,
  training,
  children,
}: {
  trainer: Sheet;
  pokemon: Sheet[];
  catalog: Catalog;
  onEdit: () => void;
  onPokemon: (sheet: Sheet) => void;
  onPointsSaved: (sheet: Sheet) => Promise<void>;
  training: ReactNode;
  children: (select: (sheet: Sheet) => void) => ReactNode;
}) {
  const [tab, setTab] = useState<Tab>("Overview");
  const [detailId, setDetailId] = useState<string | null>(null);
  const selected = pokemon.find((p) => p.id === detailId);
  function showPokemon(sheet: Sheet) {
    setDetailId(sheet.id);
    setTab("Pokémon");
  }
  const id = useId();
  const build = trainer.workflow;
  const inventory = Object.entries(trainer.inventory).filter(
    (entry): entry is [string, number] =>
      typeof entry[1] === "number" && entry[1] > 0,
  );
  const squad = pokemon
    .filter((p) => p.trainer_id === trainer.id && !p.archived)
    .sort((a, b) => a.squad_order - b.squad_order)
    .slice(0, 6);
  return (
    <section
      className="trainer-profile"
      aria-label={`${trainer.name} character profile`}
    >
      <TrainerBanner trainerId={trainer.id} name={trainer.name} onEdit={onEdit}>
        <div className="profile-name-row">
          <h2>{trainer.name}</h2>
          <span className="pill">{trainer.rank}</span>
        </div>
        <div className="profile-meta">
          {trainer.nature && <span>{trainer.nature}</span>}
          <span className="profile-money" aria-label="Money not recorded">
            <Wallet size={15} aria-hidden="true" /> Money —
          </span>
          {trainer.archived && <span>Archived</span>}
        </div>
      </TrainerBanner>
      <section
        className="profile-resource-strip"
        aria-label="Trainer resources"
      >
        <div className="profile-resources">
          <Resource label="Health" value={trainer.hp} max={trainer.max_hp} />
          {build ? (
            <Resource label="Will" value={build.will} max={build.max_will} />
          ) : (
            <p className="muted">Will unavailable for this legacy sheet.</p>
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
      <TrainerDice trainer={trainer} />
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
                  <div className="section-head">
                    <h3>Skills</h3>
                    <button onClick={onEdit}>Edit skills</button>
                  </div>
                  <div className="profile-skills">
                    <Ratings
                      values={[
                        ...new Set([...skills, ...Object.keys(trainer.skills)]),
                      ].map((skill) => [skill, trainer.skills[skill] ?? 0])}
                    />
                  </div>
                </section>
                <section className="panel profile-points">
                  <h3>Training Points</h3>
                  <p className="profile-point-balance">
                    {build?.training_points ?? 0} <span>TP available</span>
                  </p>
                  <button
                    className="primary profile-wide"
                    onClick={() => setTab("Training")}
                  >
                    Distribute points <ArrowRight size={16} />
                  </button>
                </section>
              </div>
              <div className="profile-stack">
                <section className="panel profile-squad">
                  <div className="section-head">
                    <h3>Your Pokémon</h3>
                    <span className="muted">{squad.length} / 6</span>
                  </div>
                  {squad.map((p) => {
                    const species = catalog.species.find(
                      (s) => s.AppId === p.species_id,
                    );
                    return (
                      <button
                        className="profile-companion"
                        key={p.id}
                        onClick={() => showPokemon(p)}
                      >
                        <span
                          className="profile-companion-art"
                          aria-hidden="true"
                        >
                          <Sprite entry={species ?? { Name: p.name }} trim />
                        </span>
                        <span>
                          <strong>{p.name}</strong>
                          <small className="profile-companion-meta">
                            {species?.Name && species.Name !== p.name && (
                              <span>{species.Name} · </span>
                            )}
                            <span className="profile-companion-rank">
                              {ranks.includes(p.rank) && (
                                <img
                                  className="profile-rank-icon"
                                  src={`/rank-balls/${p.rank.toLowerCase()}.png`}
                                  alt=""
                                />
                              )}
                              {p.rank}
                            </span>
                          </small>
                        </span>
                        <span className="profile-companion-health">
                          <small>
                            {p.hp}/{p.max_hp} HP
                          </small>
                          <progress
                            aria-label={`${p.name} health`}
                            value={Math.max(0, Math.min(p.hp, p.max_hp))}
                            max={Math.max(1, p.max_hp)}
                          />
                        </span>
                      </button>
                    );
                  })}
                  {Array.from({ length: 6 - squad.length }, (_, i) => (
                    <div className="profile-empty-slot" key={`empty-${i}`}>
                      <span className="profile-slot-icon">
                        <Plus size={18} />
                      </span>
                      <span>
                        Empty slot{" "}
                        <small>Add a companion in the Pokémon tab</small>
                      </span>
                    </div>
                  ))}
                  <button
                    className="profile-wide"
                    onClick={() => {
                      setDetailId(null);
                      setTab("Pokémon");
                    }}
                  >
                    View all Pokémon <ArrowRight size={16} />
                  </button>
                </section>
              </div>
            </div>
          )}
          {name === "Pokémon" && (
            <>
              <div hidden={!!selected}>{children(showPokemon)}</div>
              {selected && tab === name && (
                <PokemonDetails
                  trainer={trainer}
                  onPointsSaved={onPointsSaved}
                  sheet={selected}
                  pokemon={pokemon}
                  catalog={catalog}
                  onSelect={showPokemon}
                  onEdit={onPokemon}
                  onBack={() => setDetailId(null)}
                />
              )}
            </>
          )}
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
              {build?.age && (
                <div className="profile-background">
                  <h4>Background</h4>
                  <p>
                    <span className="muted">Age</span> {build.age}
                  </p>
                </div>
              )}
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
