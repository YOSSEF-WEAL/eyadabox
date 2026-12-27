-- Amounts are whole piastres. Invoices and payments are corrected by cancellation, never edited.
CREATE TABLE billing_services (
  id TEXT PRIMARY KEY NOT NULL,
  name TEXT NOT NULL,
  price_minor INTEGER NOT NULL CHECK (price_minor BETWEEN 0 AND 100000000),
  is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0,1)),
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE invoices (
  number INTEGER PRIMARY KEY AUTOINCREMENT,
  id TEXT NOT NULL UNIQUE,
  patient_id TEXT NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
  appointment_id TEXT REFERENCES appointments(id) ON DELETE SET NULL,
  practitioner_id TEXT REFERENCES practitioners(id) ON DELETE SET NULL,
  subtotal_minor INTEGER NOT NULL CHECK (subtotal_minor >= 0),
  discount_minor INTEGER NOT NULL DEFAULT 0 CHECK (discount_minor BETWEEN 0 AND subtotal_minor),
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','void')),
  void_reason TEXT,
  voided_by TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  voided_at TEXT,
  issued_by TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  issued_at TEXT NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  CHECK ((status = 'void') = (voided_at IS NOT NULL AND void_reason IS NOT NULL))
);
CREATE INDEX idx_invoices_patient ON invoices(patient_id, number DESC);
CREATE INDEX idx_invoices_issued ON invoices(issued_at);
CREATE INDEX idx_invoices_appointment ON invoices(appointment_id);
CREATE INDEX idx_invoices_practitioner ON invoices(practitioner_id);
CREATE TABLE invoice_items (
  invoice_id TEXT NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  service_id TEXT REFERENCES billing_services(id) ON DELETE SET NULL,
  description TEXT NOT NULL,
  quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 999),
  unit_price_minor INTEGER NOT NULL CHECK (unit_price_minor BETWEEN 0 AND 100000000),
  PRIMARY KEY (invoice_id, position)
);
CREATE INDEX idx_invoice_items_service ON invoice_items(service_id);
CREATE TABLE invoice_payments (
  receipt_number INTEGER PRIMARY KEY AUTOINCREMENT,
  invoice_id TEXT NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('payment','refund')),
  amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
  method TEXT NOT NULL CHECK (method IN ('cash','card','instapay','wallet','other')),
  received_by TEXT REFERENCES staff_users(id) ON DELETE SET NULL,
  paid_at TEXT NOT NULL
);
CREATE INDEX idx_invoice_payments_invoice ON invoice_payments(invoice_id);
CREATE INDEX idx_invoice_payments_paid ON invoice_payments(paid_at);
