/**
 * Patient phone policy (documented, explicit).
 *
 * Policy `EyadaBox/E164-Default`: clinic phones are normalised to an E.164-style
 * value (`+<country><national>`) for validation and duplicate detection.
 *
 * Rules:
 * - Recognised digits: ASCII (0-9), Arabic-Indic (U+0660..U+0669) and Extended
 *   Arabic-Indic (U+06F0..U+06F9). All are converted to ASCII digits.
 * - Allowed separators are ignored: spaces (including non-breaking U+00A0 and
 *   narrow no-break U+202F), `-`, en/em dash, `.`, `,`, `/`, `\`, `(`, `)`,
 *   `[`, `]`.
 * - A single `+` is allowed only as the first significant character (the first
 *   character that is neither a separator nor a digit). Any other placement —
 *   a second `+`, or a `+` after a digit — is rejected.
 * - Any other character (letters, `*`, `#`, control characters, …) is rejected;
 *   malformed input is never silently stripped into a valid-looking number.
 * - A leading `00` (international trunk prefix) is treated as `+`.
 * - A number without an international prefix is interpreted as a national
 *   number using the default clinic region: Egypt (+20). A leading trunk `0`
 *   is removed. This default is documented as a limitation because the clinic
 *   settings currently have no country selector.
 * - A valid result has 7..15 digits after `+` and does not start with `0`.
 * - Duplicate detection compares normalised values for equality. It never
 *   merges records; callers must ask the user to confirm.
 *
 * Existing records are never rewritten by this module. New or edited records
 * store the normalised value when it is valid, so stored values and duplicate
 * detection stay consistent.
 */

export const PHONE_POLICY_ID = "EyadaBox/E164-Default";
export const DEFAULT_COUNTRY_CALLING_CODE = "20";
export const PHONE_INVALID_CHARACTER_CODE = "PATIENT_PHONE_INVALID";

const MIN_E164_DIGITS = 7;
const MAX_E164_DIGITS = 15;
const DEFAULT_PREFIX = `+${DEFAULT_COUNTRY_CALLING_CODE}`;

const SEPARATORS = new Set([
  " ",
  "\u00A0",
  "\u202F",
  "-",
  "\u2013",
  "\u2014",
  ".",
  ",",
  "/",
  "\\",
  "(",
  ")",
  "[",
  "]",
]);

function isPhoneDigit(code: number): boolean {
  return (
    (code >= 0x30 && code <= 0x39) ||
    (code >= 0x0660 && code <= 0x0669) ||
    (code >= 0x06f0 && code <= 0x06f9)
  );
}

function digitValue(code: number): string {
  if (code >= 0x30 && code <= 0x39) return String.fromCharCode(code);
  if (code >= 0x0660 && code <= 0x0669)
    return String.fromCharCode(0x30 + (code - 0x0660));
  return String.fromCharCode(0x30 + (code - 0x06f0));
}

interface ParsedPhone {
  digits: string;
  leadingPlus: boolean;
}

/** Lenient digit extraction for search matching only. */
function extractDigits(value: string): string {
  let digits = "";
  for (const character of value) {
    const code = character.codePointAt(0);
    if (code !== undefined && isPhoneDigit(code)) digits += digitValue(code);
  }
  return digits;
}

/**
 * Strictly parses a raw phone string. Returns `null` when the input is empty or
 * contains invalid characters or a misplaced `+`.
 */
function parsePhone(raw: string | null | undefined): ParsedPhone | null {
  const trimmed = (raw ?? "").trim();
  if (!trimmed) return null;

  let digits = "";
  let leadingPlus = false;
  let sawSignificant = false;

  for (const character of trimmed) {
    const code = character.codePointAt(0);
    if (code === undefined) return null;
    if (isPhoneDigit(code)) {
      digits += digitValue(code);
      sawSignificant = true;
      continue;
    }
    if (character === "+") {
      if (sawSignificant) return null;
      sawSignificant = true;
      leadingPlus = true;
      continue;
    }
    if (SEPARATORS.has(character)) continue;
    return null;
  }

  if (!digits) return null;
  return { digits, leadingPlus };
}

function toE164(digits: string): string | null {
  if (digits.length < MIN_E164_DIGITS || digits.length > MAX_E164_DIGITS)
    return null;
  if (digits.startsWith("0")) return null;
  return `+${digits}`;
}

/**
 * Normalises a free-form phone string to `+<country><national>` or returns
 * `null` when the value is empty or cannot be validated. Idempotent for valid
 * canonical values.
 */
export function normalizePhone(raw: string | null | undefined): string | null {
  const parsed = parsePhone(raw);
  if (!parsed) return null;

  if (parsed.leadingPlus) return toE164(parsed.digits);

  if (parsed.digits.startsWith("00")) return toE164(parsed.digits.slice(2));

  const national = parsed.digits.replace(/^0+/, "");
  if (!national) return null;
  return toE164(`${DEFAULT_COUNTRY_CALLING_CODE}${national}`);
}

export function digitsForSearch(raw: string | null | undefined): string {
  return extractDigits((raw ?? "").trim());
}

export type PhoneValidation =
  | { ok: true; value: string | null }
  | { ok: false; code: "PATIENT_PHONE_INVALID" };

/**
 * Validates and normalises a patient phone. Empty input is allowed (no phone
 * stored). A non-empty value that cannot be normalised is rejected with
 * `PATIENT_PHONE_INVALID`.
 */
export function validatePhone(raw: string | null | undefined): PhoneValidation {
  const trimmed = (raw ?? "").trim();
  if (!trimmed) return { ok: true, value: null };
  const normalized = normalizePhone(trimmed);
  if (!normalized) return { ok: false, code: PHONE_INVALID_CHARACTER_CODE };
  return { ok: true, value: normalized };
}

export function phonesMatch(
  first: string | null | undefined,
  second: string | null | undefined,
): boolean {
  const left = normalizePhone(first);
  const right = normalizePhone(second);
  return left !== null && right !== null && left === right;
}

export function isDefaultRegion(value: string | null | undefined): boolean {
  return normalizePhone(value)?.startsWith(DEFAULT_PREFIX) ?? false;
}
