export function rollLocalDice(
  count: number,
  sample = () => crypto.getRandomValues(new Uint8Array(1))[0],
): number[] {
  if (!Number.isInteger(count) || count < 1 || count > 100)
    throw new RangeError("Dice count must be between 1 and 100");
  const dice: number[] = [];
  while (dice.length < count) {
    const value = sample();
    if (value < 252) dice.push((value % 6) + 1);
  }
  return dice;
}
