import type { CSSProperties, ReactNode } from "react";
import {
  Circle,
  Crosshair,
  Swords,
  Users,
  Zap,
  type LucideIcon,
} from "lucide-react";
import { pokemonTypeVisual } from "./pokemonTypeVisuals";
import { catalogCategoryVisuals } from "./CatalogVisuals";
import ItemSprite from "./ItemSprite";
import type { CatalogKind } from "./catalog";
import "./catalog-entry-card.css";
import "./MoveCards.css";

type Entry = Record<string, unknown>;
type Kind = Exclude<CatalogKind, "species">;
const present = (value: unknown): boolean =>
  value !== undefined &&
  value !== null &&
  value !== "" &&
  (typeof value !== "object" || Object.keys(value).length > 0);
const label = (key: string) =>
  key.replace(/([a-z])([A-Z])/g, "$1 $2").replace(/_/g, " ");

// Keep nested card data readable without flattening arrays or losing false/zero.
function Value({ value }: { value: unknown }): ReactNode {
  if (!present(value)) return "Not recorded";
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (Array.isArray(value))
    return (
      <ul className="catalog-value-list">
        {value.map((item, i) => (
          <li key={i}>
            <Value value={item} />
          </li>
        ))}
      </ul>
    );
  if (typeof value === "object")
    return (
      <dl className="catalog-value-fields">
        {Object.entries(value as Entry)
          .filter(([, v]) => present(v))
          .map(([key, item]) => (
            <div key={key}>
              <dt>{label(key)}</dt>
              <dd>
                <Value value={item} />
              </dd>
            </div>
          ))}
      </dl>
    );
  return String(value);
}
function Facts({ rows }: { rows: [string, unknown, LucideIcon?][] }) {
  return (
    <dl className="compendium-facts">
      {rows.map(([name, value, Icon]) => (
        <div key={name}>
          <dt>
            {Icon && <Icon aria-hidden="true" />}
            {name}
          </dt>
          <dd>
            <Value value={value} />
          </dd>
        </div>
      ))}
    </dl>
  );
}
function Section({ title, value }: { title: string; value: unknown }) {
  return (
    <section className="catalog-card-section">
      <h3>{title}</h3>
      <div className="catalog-card-copy">
        <Value value={value} />
      </div>
    </section>
  );
}
const commonFields = [
  "Name",
  "AppId",
  "_id",
  "Description",
  "Effect",
  "Image",
  "Review",
  "JsonReview",
];
const fields: Record<Kind, string[]> = {
  moves: [
    "Type",
    "Category",
    "Power",
    "Accuracy1",
    "Accuracy2",
    "Damage1",
    "Damage2",
    "Target",
    "Attributes",
    "AddedEffects",
    "LegacyNames",
  ],
  abilities: [],
  items: [
    "Pocket",
    "Category",
    "OneUse",
    "TrainerPrice",
    "PMDPrice",
    "PMD",
    "Source",
    "ForPokemon",
    "ForTypes",
    "Boost",
    "Value",
    "HealthRestored",
    "Cures",
    "MaxMovePower",
  ],
  natures: ["Nature", "Confidence", "Keywords"],
};
function SupportingDetails({ kind, entry }: { kind: Kind; entry: Entry }) {
  const extra = Object.entries(entry).filter(
    ([key, value]) =>
      !commonFields.includes(key) &&
      !fields[kind].includes(key) &&
      present(value),
  );
  if (!extra.length) return null;
  return (
    <details className="catalog-supporting-details">
      <summary>Additional reference details</summary>
      {extra.map(([key, value]) => (
        <Section key={key} title={label(key)} value={value} />
      ))}
    </details>
  );
}
function MoveCard({ entry }: { entry: Entry }) {
  const type = pokemonTypeVisual(String(entry.Type ?? ""));
  const TypeIcon = type?.icon ?? Circle;
  const pool = (first: unknown, second: unknown) =>
    [first, second].filter(present).join(" + ") || undefined;
  return (
    <div
      className="move-card"
      style={{ "--move-type-color": type?.color ?? "#d8dbe8" } as CSSProperties}
    >
      <header className="move-card-heading">
        <span className="move-card-medallion" aria-hidden="true">
          <TypeIcon />
        </span>
        <h2>{String(entry.Name)}</h2>
        <span className="move-card-tags">
          {[entry.Type, entry.Category].filter(present).join(" · ")}
        </span>
      </header>
      <Facts
        rows={[
          ["Power", entry.Power, Zap],
          [
            "Accuracy sources",
            pool(entry.Accuracy1, entry.Accuracy2),
            Crosshair,
          ],
          ["Damage sources", pool(entry.Damage1, entry.Damage2), Swords],
          ["Target", entry.Target, Users],
        ]}
      />
      <Section title="Effect" value={entry.Effect} />
      <Section title="Description" value={entry.Description} />
      {present(entry.Attributes) && (
        <Section title="Move traits" value={entry.Attributes} />
      )}
      {present(entry.LegacyNames) && (
        <Section title="Also known as" value={entry.LegacyNames} />
      )}
    </div>
  );
}
function AbilityCard({ entry }: { entry: Entry }) {
  return (
    <>
      <Section title="Effect" value={entry.Effect} />
      <Section title="Description" value={entry.Description} />
    </>
  );
}
function ItemCard({ entry }: { entry: Entry }) {
  const usage =
    typeof entry.OneUse === "boolean"
      ? entry.OneUse
        ? "Consumed on use"
        : "Not consumed on use"
      : undefined;
  const optional: [string, unknown][] = [
    ["PMD price", entry.PMDPrice],
    ["PMD entry", entry.PMD],
    ["Source", entry.Source],
  ];
  const effects: [string, unknown][] = [
    ["HP restored", entry.HealthRestored],
    ["Cures", entry.Cures],
    ["Boost", entry.Boost],
    ["Boost value", entry.Value],
    ["Max Move power", entry.MaxMovePower],
  ];
  const restrictions: [string, unknown][] = [
    ["For Pokémon", entry.ForPokemon],
    ["For types", entry.ForTypes],
  ];
  return (
    <>
      <Facts
        rows={[
          ["Pocket", entry.Pocket],
          ["Category", entry.Category],
          ["Use", usage],
          ["Trainer price", entry.TrainerPrice],
          ...optional.filter(([, value]) => present(value)),
        ]}
      />
      <Section title="Description" value={entry.Description} />
      {present(entry.Effect) && <Section title="Effect" value={entry.Effect} />}
      {effects.some(([, value]) => present(value)) && (
        <section className="catalog-card-section">
          <h3>Recovery and bonuses</h3>
          <Facts rows={effects.filter(([, value]) => present(value))} />
        </section>
      )}
      {restrictions.some(([, value]) => present(value)) && (
        <section className="catalog-card-section">
          <h3>Applies to</h3>
          <Facts rows={restrictions.filter(([, value]) => present(value))} />
        </section>
      )}
    </>
  );
}
function NatureCard({ entry }: { entry: Entry }) {
  const keywords =
    typeof entry.Keywords === "string"
      ? entry.Keywords.split(",")
          .map((k) => k.trim())
          .filter(Boolean)
      : null;
  return (
    <>
      <Facts
        rows={[
          ["Confidence", entry.Confidence],
          ["Nature", entry.Nature],
        ]}
      />
      <section className="catalog-card-section">
        <h3>Personality traits</h3>
        {keywords?.length ? (
          <ul className="catalog-keywords">
            {keywords.map((keyword, i) => (
              <li key={i}>{keyword}</li>
            ))}
          </ul>
        ) : (
          <Value value={entry.Keywords} />
        )}
      </section>
      <Section title="Personality" value={entry.Description} />
      {present(entry.Effect) && <Section title="Effect" value={entry.Effect} />}
    </>
  );
}
const cards = {
  moves: MoveCard,
  abilities: AbilityCard,
  items: ItemCard,
  natures: NatureCard,
};
const names = {
  moves: "Move",
  abilities: "Ability",
  items: "Item",
  natures: "Nature",
};
export default function CatalogEntryCard({
  kind,
  entry,
}: {
  kind: Kind;
  entry: Entry;
}) {
  const Card = cards[kind];
  const visual = kind === "moves" ? undefined : catalogCategoryVisuals[kind];
  const Icon = visual?.icon ?? Circle;
  return (
    <article
      className="catalog-entry-card compendium-reference-detail"
      aria-label={`${String(entry.Name)} ${names[kind].toLowerCase()} reference`}
    >
      {visual ? (
        <div
          className="move-card"
          style={{ "--move-type-color": visual.color } as CSSProperties}
        >
          <header className="move-card-heading">
            <span className="move-card-medallion" aria-hidden="true">
              {kind === "items" ? (
                <ItemSprite name={String(entry.Name)} />
              ) : (
                <Icon />
              )}
            </span>
            <h2>{String(entry.Name)}</h2>
            <span className="move-card-tags">{visual.label}</span>
          </header>
          <Card entry={entry} />
          <SupportingDetails kind={kind} entry={entry} />
        </div>
      ) : (
        <Card entry={entry} />
      )}
    </article>
  );
}
