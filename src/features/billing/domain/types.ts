export const paymentMethods = ["cash", "card", "instapay", "wallet", "other"] as const;
export type PaymentMethod = (typeof paymentMethods)[number];
/** Every amount is whole piastres. */
export interface Service { id: string; name: string; priceMinor: number; isActive: boolean; revision: number }
export interface ServiceInput { name: string; priceMinor: number; isActive: boolean }
export interface InvoiceItem { description: string; quantity: number; unitPriceMinor: number }
export interface Payment { receiptNumber: number; kind: "payment" | "refund"; amountMinor: number; method: PaymentMethod; receivedBy: string | null; paidAt: string }
export interface Invoice {
  id: string; number: number; patientId: string; patientName: string;
  appointmentId: string | null; appointmentStartsAt: string | null; practitionerName: string | null;
  subtotalMinor: number; discountMinor: number; totalMinor: number; paidMinor: number;
  status: "active" | "void"; voidReason: string | null; issuedBy: string | null; issuedAt: string; revision: number;
  items: InvoiceItem[]; payments: Payment[];
}
export interface PaymentInput { amountMinor: number; method: PaymentMethod }
export interface InvoiceInput {
  id: string; patientId: string; appointmentId: string | null; practitionerId: string | null;
  items: (InvoiceItem & { serviceId: string | null })[]; discountMinor: number; payment: PaymentInput | null;
}
export interface PatientAccount { balanceMinor: number; invoices: Invoice[]; nextOffset: number | null }
export interface Outstanding { totalMinor: number; patientCount: number; patients: { patientId: string; patientName: string; phone: string | null; balanceMinor: number }[]; nextOffset: number | null }
export interface CollectionGroup { label: string | null; receivedMinor: number; refundedMinor: number }
export interface CollectionEntry { receiptNumber: number; invoiceNumber: number; patientId: string; patientName: string; kind: "payment" | "refund"; amountMinor: number; method: PaymentMethod; receivedBy: string | null; paidAt: string }
export interface Collection { receivedMinor: number; refundedMinor: number; invoiceCount: number; invoicedMinor: number; discountMinor: number; methods: CollectionGroup[]; practitioners: CollectionGroup[]; entries: CollectionEntry[]; nextOffset: number | null }
