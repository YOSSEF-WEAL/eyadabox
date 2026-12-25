import type { Counts } from "./types";

export function reportRates(counts: Counts) {
  const decided = counts.completed + counts.no_show;
  return {
    completion: decided ? counts.completed / decided : null,
    noShow: decided ? counts.no_show / decided : null,
    cancellation: counts.total ? counts.cancelled / counts.total : null,
  };
}
export function formatRate(rate: number | null, locale: string): string {
  return rate === null
    ? "—"
    : new Intl.NumberFormat(locale, {
        style: "percent",
        maximumFractionDigits: 1,
      }).format(rate);
}
