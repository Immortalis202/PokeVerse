export function Ratings({ values }: { values: [string, number][] }) {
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

export function Resource({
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
