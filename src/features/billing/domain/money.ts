/** Reads a typed amount of pounds as whole piastres, without floating-point arithmetic. */
export function parseMoney(value: string): number | null {
  const text = value.trim().replace(/[٠-٩]/g, (digit) => String(digit.charCodeAt(0) - 0x660)).replace("٫", ".");
  const match = /^(\d{1,7})(?:\.(\d{1,2}))?$/.exec(text);
  // A comma could mean thousands or a decimal point, so it is refused rather than guessed.
  return match ? Number(match[1]) * 100 + Number((match[2] ?? "").padEnd(2, "0")) : null;
}
/** Plain text for an input, e.g. 150 or 150.50. */
export function moneyText(minor: number): string {
  const rest = minor % 100;
  return `${Math.floor(minor / 100)}${rest ? `.${String(rest).padStart(2, "0")}` : ""}`;
}
export function formatMoney(minor: number, language: string): string {
  const digits = minor % 100 ? 2 : 0;
  return new Intl.NumberFormat(language === "ar" ? "ar-EG" : "en-GB", { style: "currency", currency: "EGP", minimumFractionDigits: digits, maximumFractionDigits: digits }).format(minor / 100);
}
