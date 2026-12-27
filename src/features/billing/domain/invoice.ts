import { parseMoney } from "./money.ts";
import type { InvoiceInput, PaymentMethod } from "./types";

export interface DraftLine { key: number; serviceId: string | null; description: string; quantity: string; price: string }
export interface Draft { lines: DraftLine[]; discount: string; paid: string; method: PaymentMethod; appointmentId: string; practitionerId: string }
export type DraftError = "lines" | "discount" | "paid";

function lineTotal(line: DraftLine): number | null {
  const price = parseMoney(line.price), quantity = /^[1-9]\d{0,2}$/.test(line.quantity) ? Number(line.quantity) : null;
  return price === null || quantity === null || price > 100_000_000 || (!line.serviceId && !line.description.trim()) ? null : price * quantity;
}
export function draftTotals(draft: Draft): { subtotal: number; total: number; error: DraftError | null; discount: number; paid: number } {
  const lines = draft.lines.map(lineTotal);
  const subtotal = lines.reduce<number>((sum, value) => sum + (value ?? 0), 0);
  const discount = draft.discount.trim() ? parseMoney(draft.discount) : 0, paid = draft.paid.trim() ? parseMoney(draft.paid) : 0;
  const total = Math.max(0, subtotal - (discount ?? 0));
  const error = !lines.length || lines.includes(null) ? "lines" : discount === null || discount > subtotal ? "discount" : paid === null || paid > total ? "paid" : null;
  return { subtotal, total, error, discount: discount ?? 0, paid: paid ?? 0 };
}
export function invoiceInput(id: string, patientId: string, draft: Draft): InvoiceInput {
  const { error, discount, paid } = draftTotals(draft);
  if (error) throw new Error("DATA_INVALID");
  return {
    id, patientId, appointmentId: draft.appointmentId || null, practitionerId: draft.practitionerId || null,
    items: draft.lines.map((line) => ({ serviceId: line.serviceId, description: line.description.trim(), quantity: Number(line.quantity), unitPriceMinor: parseMoney(line.price)! })),
    discountMinor: discount, payment: paid ? { amountMinor: paid, method: draft.method } : null,
  };
}
export function newInvoiceId(): string {
  return crypto.randomUUID().replaceAll("-", "");
}
