import { useCharacterSession } from "./characterSession";
import { HeldItemPicker } from "./TrainerBag";
import { useState, useEffect, useRef, type CSSProperties } from "react";
import {
  ArrowLeft,
  Pencil,
  ChevronsUp,
  SlidersHorizontal,
  TriangleAlert,
} from "lucide-react";
import { api, desktop } from "./api";
import PokemonPointEditor, {
  pointRequest,
  pointWarnings,
} from "./PokemonPointEditor";
import { previewPoints } from "./previewPoints";
import { type Catalog, attributes, ranks } from "./catalog";
import type { Sheet } from "./bindings/Sheet";
import { Sprite } from "./CatalogVisuals";
import { MoveCard, findMove } from "./MoveCards";
import { Ratings, Resource } from "./ProfileStats";
import { pokemonTypeVisual } from "./pokemonTypeVisuals";
import { skills } from "./skills";
import "./PokemonDetails.css";

const sections = ["Summary", "Skills", "Moves", "Training", "Notes"] as const;
function KnownMoves({
  sheet,
  catalog,
  expanded,
}: {
  sheet: Sheet;
  catalog: Catalog;
  expanded: boolean;
}) {
  const [open, setOpen] = useState<string[]>(expanded ? sheet.moves : []);
  return (
    <section className="panel partner-moves">
      <h3>Known moves</h3>
      {!sheet.moves.length && <p className="muted">No moves recorded.</p>}
      <div className="compendium-learnset-moves move-card-grid">
        {sheet.moves.map((name) => {
          const selected = open.includes(name);
          return (
            <MoveCard
              key={name}
              name={name}
              catalog={catalog}
              entry={findMove(catalog, name)}
              selected={false}
              opensDialog={false}
              initialHighlight={false}
              showPower
              showDescription={selected}
              onSelect={() =>
                setOpen(
                  selected ? open.filter((n) => n !== name) : [...open, name],
                )
              }
            />
          );
        })}
      </div>
    </section>
  );
}

export default function PokemonDetails({
  sheet,
  trainer,
  onSheetSaved,
  pokemon,
  catalog,
  onSelect,
  onEdit,
  onBack,
}: {
  sheet: Sheet;
  trainer: Sheet;
  onSheetSaved: (sheet: Sheet, updatedTrainer?: Sheet) => Promise<void>;
  pokemon: Sheet[];
  catalog: Catalog;
  onSelect: (p: Sheet) => void;
  onEdit: (p: Sheet) => void;
  onBack: () => void;
}) {
  const { campaign, readOnly } = useCharacterSession();
  const [section, setSection] = useState<(typeof sections)[number]>("Summary");
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
    heading.current?.scrollIntoView({ block: "nearest" });
  }, [sheet.id]);
  const live = pokemon.filter((p) => !p.archived);
  const species = (p: Sheet) =>
    catalog.species.find((s) => s.AppId === p.species_id);
  const entry = species(sheet);
  const build = sheet.workflow;
  const [editor, setEditor] = useState<"rank" | "points" | null>(null);
  const [flags, setFlags] = useState<{ sheet: Sheet; messages: string[] }>();
  const reviewed = !!build && build.status !== "review";
  const canEdit = !readOnly && reviewed && !sheet.archived && !trainer.archived;
  useEffect(() => {
    if (!reviewed) return;
    let active = true;
    const request = pointRequest(sheet, trainer, catalog);
    (desktop
      ? campaign
        ? api.previewCampaignWorkflow(campaign, request)
        : Promise.reject({
            code: "campaign_required",
            message: "Open a campaign to check character changes.",
            conflicts: [],
          })
      : previewPoints(request, sheet, trainer)
    )
      .then((result) => {
        if (active)
          setFlags({
            sheet,
            messages: pointWarnings(result.warnings),
          });
      })
      .catch(() => {
        if (active)
          setFlags({ sheet, messages: ["Point limits could not be checked."] });
      });
    return () => {
      active = false;
    };
  }, [sheet, trainer, catalog, reviewed, campaign]);
  const scene =
    entry?.Type1 === "Fire"
      ? "johto"
      : entry?.Type1 === "Water"
        ? "hoenn"
        : entry?.Type1 === "Grass"
          ? "hisui"
          : "kanto";
  const row = (p: Sheet) => (
    <button
      type="button"
      className="profile-companion"
      key={p.id}
      aria-current={p.id === sheet.id}
      onClick={() => onSelect(p)}
    >
      <span className="profile-companion-art">
        <Sprite entry={species(p) ?? { Name: p.name }} trim />
      </span>
      <span>
        <strong>{p.name}</strong>
        <small className="profile-companion-rank">
          {ranks.includes(p.rank) && (
            <img
              className="profile-rank-icon"
              src={"/rank-balls/" + p.rank.toLowerCase() + ".png"}
              alt=""
            />
          )}
          {p.rank}
        </small>
      </span>
      <span className="profile-companion-health">
        <small>
          {p.hp}/{p.max_hp} HP
        </small>
        <progress max={Math.max(1, p.max_hp)} value={Math.max(0, p.hp)} />
      </span>
    </button>
  );
  return (
    <div className="partner-view">
      <aside className="panel partner-switch">
        <button className="partner-back" onClick={onBack}>
          <ArrowLeft size={15} />
          All Pokémon
        </button>
        <div className="section-head">
          <h3>Active team</h3>
          <span className="muted">{Math.min(live.length, 6)} / 6</span>
        </div>
        {live.slice(0, 6).map(row)}
        {live.length > 6 && (
          <details open={live.slice(6).includes(sheet)}>
            <summary>Reserve · {live.length - 6}</summary>
            {live.slice(6).map(row)}
          </details>
        )}
        {pokemon.some((p) => p.archived) && (
          <details open={sheet.archived}>
            <summary>Archived</summary>
            {pokemon.filter((p) => p.archived).map(row)}
          </details>
        )}
      </aside>
      <div className="partner-main">
        <div className="partner-mobile">
          <button onClick={onBack}>
            <ArrowLeft size={15} />
            All Pokémon
          </button>
          <select
            aria-label="Switch Pokémon"
            value={sheet.id}
            onChange={(e) => {
              const p = pokemon.find((p) => p.id === e.target.value);
              if (p) onSelect(p);
            }}
          >
            {pokemon.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
                {p.archived ? " (archived)" : ""}
              </option>
            ))}
          </select>
        </div>
        <header
          className="partner-hero"
          style={
            {
              "--scene": "url(/trainer-fields/" + scene + ".webp)",
            } as CSSProperties
          }
        >
          <div className="partner-art">
            <Sprite entry={entry ?? { Name: sheet.name }} trim />
          </div>
          <div className="partner-info">
            <div className="partner-index">
              {entry && "#" + entry.DexID}
              {entry && entry.Name !== sheet.name && " · " + entry.Name}
              {sheet.archived && " · Archived"}
            </div>
            <div className="partner-name">
              <h2 ref={heading} tabIndex={-1}>
                {sheet.name}{" "}
                {sheet.gender === "female"
                  ? "♀"
                  : sheet.gender === "male"
                    ? "♂"
                    : ""}
              </h2>
              <span className="trainer-roster-types">
                {[entry?.Type1, entry?.Type2].filter(Boolean).map((t) => (
                  <span
                    key={t}
                    style={
                      {
                        "--roster-type":
                          pokemonTypeVisual(t)?.color ?? "var(--text)",
                      } as CSSProperties
                    }
                  >
                    {t}
                  </span>
                ))}
              </span>
              <span className="profile-companion-rank">
                {ranks.includes(sheet.rank) && (
                  <img
                    className="profile-rank-icon"
                    src={"/rank-balls/" + sheet.rank.toLowerCase() + ".png"}
                    alt=""
                  />
                )}
                {sheet.rank}
              </span>
              <button onClick={() => onEdit(sheet)}>
                <Pencil size={14} />
                Edit Pokémon
              </button>
            </div>
            <dl className="partner-facts">
              {[
                ["Nature", sheet.nature],
                ["Ability", sheet.ability],
              ].map(([label, value]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{value || "—"}</dd>
                </div>
              ))}
              <div>
                <dt>Held item</dt>
                <dd>
                  <HeldItemPicker
                    key={sheet.id}
                    sheet={sheet}
                    trainer={trainer}
                    catalog={catalog}
                    onSaved={onSheetSaved}
                  />
                </dd>
              </div>
            </dl>
            <div className="partner-bars">
              <Resource label="Health" value={sheet.hp} max={sheet.max_hp} />
              {build && build.max_will > 0 && (
                <Resource
                  label="Will"
                  value={build.will}
                  max={build.max_will}
                />
              )}
            </div>
            {!!sheet.conditions.length && <p>{sheet.conditions.join(" · ")}</p>}
          </div>
        </header>
        <div className="partner-tools">
          <nav className="profile-tabs" aria-label="Pokémon details">
            {sections.map((s) => (
              <button
                key={s}
                aria-pressed={section === s}
                onClick={() => setSection(s)}
              >
                {s}
              </button>
            ))}
          </nav>
          {canEdit && (
            <div className="partner-point-actions">
              <strong>{build.training_points} TP</strong>
              <button onClick={() => setEditor("points")}>
                <SlidersHorizontal size={14} />
                Edit points
              </button>
              {sheet.rank !== ranks[ranks.length - 1] && (
                <button className="primary" onClick={() => setEditor("rank")}>
                  <ChevronsUp size={16} />
                  Rank up
                </button>
              )}
            </div>
          )}
        </div>
        {flags?.sheet === sheet && flags.messages.length > 0 && (
          <details className="partner-point-warning">
            <summary>
              <TriangleAlert size={15} />
              {flags.messages[0].startsWith("Point limits")
                ? "Point limits unavailable"
                : "Over the normal point limit"}{" "}
              · {flags.messages.length}{" "}
              {flags.messages.length === 1 ? "notice" : "notices"}
            </summary>
            <ul>
              {flags.messages.map((m) => (
                <li key={m}>{m}</li>
              ))}
            </ul>
          </details>
        )}
        {editor && canEdit && (
          <PokemonPointEditor
            sheet={sheet}
            trainer={trainer}
            catalog={catalog}
            rankUp={editor === "rank"}
            onClose={() => setEditor(null)}
            onSaved={onSheetSaved}
          />
        )}
        {section === "Summary" && (
          <div className="partner-summary">
            <div className="profile-stack">
              <section className="panel">
                <h3>Attributes</h3>
                <Ratings
                  values={attributes.map((a) => [a, sheet.stats[a] ?? 0])}
                />
              </section>
              {build && (
                <section className="panel">
                  <h3>Socials</h3>
                  <Ratings
                    values={["Tough", "Cool", "Beauty", "Cute", "Clever"].map(
                      (a) => [a, sheet.stats[a] ?? 1 + (build.socials[a] ?? 0)],
                    )}
                  />
                </section>
              )}
            </div>
            <KnownMoves
              key={sheet.id}
              sheet={sheet}
              catalog={catalog}
              expanded={false}
            />
          </div>
        )}
        {section === "Moves" && (
          <KnownMoves key={sheet.id} sheet={sheet} catalog={catalog} expanded />
        )}
        {section === "Skills" && (
          <section className="panel profile-skills">
            <h3>Skills</h3>
            <Ratings
              values={[
                ...new Set([...skills, ...Object.keys(sheet.skills)]),
              ].map((a) => [a, sheet.skills[a] ?? 0])}
            />
          </section>
        )}
        {section === "Training" && (
          <section className="panel">
            <h3>Training</h3>
            <dl className="partner-facts">
              <div>
                <dt>{build ? "Training points" : "XP"}</dt>
                <dd>{build?.training_points ?? sheet.xp}</dd>
              </div>
              {build && (
                <>
                  <div>
                    <dt>Loyalty</dt>
                    <dd>{build.loyalty}</dd>
                  </div>
                  <div>
                    <dt>Happiness</dt>
                    <dd>{build.happiness}</dd>
                  </div>
                </>
              )}
            </dl>
            <button onClick={() => onEdit(sheet)}>
              {reviewed
                ? "Manage training"
                : "Review sheet to unlock progression"}
            </button>
          </section>
        )}
        {section === "Notes" && (
          <section className="panel">
            <h3>Notes</h3>
            <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
              {sheet.notes || "No notes recorded."}
            </p>
            <button onClick={() => onEdit(sheet)}>Edit notes</button>
          </section>
        )}
      </div>
    </div>
  );
}
