import { invokeData } from "@/lib/database/nativeClient";
import type { Collection, Invoice, InvoiceInput, Outstanding, PatientAccount, PaymentInput, PaymentMethod, Service, ServiceInput } from "../domain/types";

export const billingService = {
  services: () => invokeData<Service[]>("billing_services_list"),
  saveService: (input: ServiceInput, existing?: Service) => invokeData<void>("billing_service_save", { serviceId: existing?.id ?? null, expectedRevision: existing?.revision ?? null, input }),
  create: (input: InvoiceInput) => invokeData<Invoice>("billing_invoice_create", { input }),
  pay: (invoice: Invoice, payment: PaymentInput) => invokeData<Invoice>("billing_payment_add", { invoiceId: invoice.id, expectedRevision: invoice.revision, payment }),
  /** Cancels the invoice and records everything paid as returned. */
  void: (invoice: Invoice, reason: string, refundMethod: PaymentMethod | null) => invokeData<Invoice>("billing_invoice_void", { invoiceId: invoice.id, expectedRevision: invoice.revision, reason, refundMethod }),
  patient: (patientId: string, offset: number) => invokeData<PatientAccount>("billing_patient", { patientId, offset }),
  outstanding: (offset: number) => invokeData<Outstanding>("billing_outstanding", { offset }),
  collection: (from: string, to: string, offset: number) => invokeData<Collection>("billing_collection", { from, to, offset }),
};
