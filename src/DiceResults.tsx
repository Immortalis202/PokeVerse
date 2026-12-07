export default function DiceResults({ dice }: { dice: readonly number[] }) {
  return (
    <div className="dice-recap" role="status">
      <ol
        className="dice-results"
        aria-label="Individual dice results"
        tabIndex={0}
      >
        {dice.map((face, index) => (
          <li
            key={index}
            data-face={face}
            aria-label={`Die ${index + 1} rolled ${face}`}
          >
            {face}
          </li>
        ))}
      </ol>
      <div className="dice-total">
        Sum <strong>{dice.reduce((sum, face) => sum + face, 0)}</strong>
      </div>
    </div>
  );
}
