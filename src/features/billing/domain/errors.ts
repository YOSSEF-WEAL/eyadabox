const errors: Record<string, string> = {
  BILLING_STALE: "stale", BILLING_OVERPAID: "overpaid", BILLING_DISCOUNT: "discount", BILLING_PRICE_CHANGED: "priceChanged", BILLING_SERVICE_EXISTS: "serviceExists", BILLING_REFUND_REQUIRED: "refund", PATIENT_ARCHIVED: "archived",
};
/** Known codes get their own text; anything else already carries a readable message. */
export function billingError(error: unknown, t: (key: string) => string): string {
  const code = error instanceof Error ? error.message : String(error);
  return errors[code] ? t(`clinic.billing.errors.${errors[code]}`) : /^[A-Z_]+$/.test(code) ? t("clinic.dataErrors.unavailable") : code;
}
