// Fixed positions face the patient: their right is the first half in both locales.
export const toothRows = [
  [18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28],
  [48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38],
  [55,54,53,52,51,61,62,63,64,65],
  [85,84,83,82,81,71,72,73,74,75],
] as const;
export function toothFocusIndex(key: string, current: number, length: number): number {
  if (key === "Home") return 0;
  if (key === "End") return length - 1;
  if (key === "ArrowRight") return Math.min(length - 1, current + 1);
  if (key === "ArrowLeft") return Math.max(0, current - 1);
  return current;
}
