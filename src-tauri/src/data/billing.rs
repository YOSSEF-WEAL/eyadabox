//! Prices, invoices and payments in whole piastres. See docs/tasks/16-clinic-billing.md.
use super::*;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

const MAX_PRICE: i64 = 100_000_000;
const PAGE: i64 = 50;
const PAID: &str = "coalesce((SELECT sum(CASE kind WHEN 'payment' THEN amount_minor ELSE -amount_minor END) FROM invoice_payments WHERE invoice_id=i.id),0)";

fn cashier(db: &Connection, cache: &Cache) -> Result<SafeUser> {
    let user = signed_in(db, cache)?;
    if !matches!(user.role.as_str(), "admin" | "receptionist") {
        return Err("DATA_FORBIDDEN".into());
    }
    Ok(user)
}
fn valid_method(method: &str) -> Result<()> {
    if matches!(method, "cash" | "card" | "instapay" | "wallet" | "other") {
        Ok(())
    } else {
        Err("DATA_INVALID".into())
    }
}
fn begin(db: &mut Connection) -> Result<rusqlite::Transaction<'_>> {
    db.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(unavailable)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub id: String,
    pub name: String,
    pub price_minor: i64,
    pub is_active: bool,
    pub revision: i64,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceInput {
    pub name: String,
    pub price_minor: i64,
    pub is_active: bool,
}
pub fn services(db: &Connection, cache: &Cache) -> Result<Vec<Service>> {
    cashier(db, cache)?;
    collect(
        db,
        "SELECT id,name,price_minor,is_active,revision FROM billing_services ORDER BY is_active DESC,name COLLATE NOCASE,id",
        [],
        |r| {
            Ok(Service {
                id: r.get(0)?,
                name: r.get(1)?,
                price_minor: r.get(2)?,
                is_active: r.get(3)?,
                revision: r.get(4)?,
            })
        },
    )
}
pub fn save_service(
    db: &mut Connection,
    cache: &Cache,
    service_id: Option<String>,
    expected: Option<i64>,
    input: ServiceInput,
) -> Result<()> {
    let tx = begin(db)?;
    let actor = admin(&tx, cache)?;
    let name = text(&input.name, 200, true)?;
    if !(0..=MAX_PRICE).contains(&input.price_minor) || service_id.is_some() != expected.is_some() {
        return Err("DATA_INVALID".into());
    }
    let duplicate: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM billing_services WHERE name=?1 COLLATE NOCASE AND id IS NOT ?2)",
            params![name, service_id],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    if duplicate {
        return Err("BILLING_SERVICE_EXISTS".into());
    }
    let stamp = stamp(&tx)?;
    let target = match service_id {
        Some(target) => {
            let changed = tx.execute("UPDATE billing_services SET name=?2,price_minor=?3,is_active=?4,revision=revision+1,updated_at=?5 WHERE id=?1 AND revision=?6",params![target,name,input.price_minor,input.is_active,stamp,expected]).map_err(unavailable)?;
            if changed != 1 {
                return Err("BILLING_STALE".into());
            }
            target
        }
        None => {
            let target = id(&tx)?;
            tx.execute("INSERT INTO billing_services(id,name,price_minor,is_active,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?5)",params![target,name,input.price_minor,input.is_active,stamp]).map_err(unavailable)?;
            target
        }
    };
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "billing.service_save",
        "billing_service",
        &target,
        None,
    )?;
    tx.commit().map_err(unavailable)
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub description: String,
    pub quantity: i64,
    pub unit_price_minor: i64,
}
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub receipt_number: i64,
    pub kind: String,
    pub amount_minor: i64,
    pub method: String,
    pub received_by: Option<String>,
    pub paid_at: String,
}
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Invoice {
    pub id: String,
    pub number: i64,
    pub patient_id: String,
    pub patient_name: String,
    pub appointment_id: Option<String>,
    pub appointment_starts_at: Option<String>,
    pub practitioner_name: Option<String>,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub total_minor: i64,
    pub paid_minor: i64,
    pub status: String,
    pub void_reason: Option<String>,
    pub issued_by: Option<String>,
    pub issued_at: String,
    pub revision: i64,
    pub items: Vec<Item>,
    pub payments: Vec<Payment>,
}
fn load(db: &Connection, invoice_id: &str) -> Result<Invoice> {
    let mut invoice = db
        .query_row(
            &format!("SELECT i.id,i.number,i.patient_id,p.full_name,i.appointment_id,a.starts_at,d.display_name,i.subtotal_minor,i.discount_minor,{PAID},i.status,i.void_reason,u.display_name,i.issued_at,i.revision FROM invoices i JOIN patients p ON p.id=i.patient_id LEFT JOIN appointments a ON a.id=i.appointment_id LEFT JOIN practitioners d ON d.id=i.practitioner_id LEFT JOIN staff_users u ON u.id=i.issued_by WHERE i.id=?1"),
            [invoice_id],
            |r| {
                let (subtotal, discount): (i64, i64) = (r.get(7)?, r.get(8)?);
                Ok(Invoice {
                    id: r.get(0)?,
                    number: r.get(1)?,
                    patient_id: r.get(2)?,
                    patient_name: r.get(3)?,
                    appointment_id: r.get(4)?,
                    appointment_starts_at: r.get(5)?,
                    practitioner_name: r.get(6)?,
                    subtotal_minor: subtotal,
                    discount_minor: discount,
                    total_minor: subtotal - discount,
                    paid_minor: r.get(9)?,
                    status: r.get(10)?,
                    void_reason: r.get(11)?,
                    issued_by: r.get(12)?,
                    issued_at: r.get(13)?,
                    revision: r.get(14)?,
                    items: vec![],
                    payments: vec![],
                })
            },
        )
        .optional()
        .map_err(unavailable)?
        .ok_or("DATA_NOT_FOUND")?;
    invoice.items = collect(db,"SELECT description,quantity,unit_price_minor FROM invoice_items WHERE invoice_id=?1 ORDER BY position",[invoice_id],|r|Ok(Item{description:r.get(0)?,quantity:r.get(1)?,unit_price_minor:r.get(2)?}))?;
    invoice.payments = collect(db,"SELECT y.receipt_number,y.kind,y.amount_minor,y.method,u.display_name,y.paid_at FROM invoice_payments y LEFT JOIN staff_users u ON u.id=y.received_by WHERE y.invoice_id=?1 ORDER BY y.receipt_number",[invoice_id],|r|Ok(Payment{receipt_number:r.get(0)?,kind:r.get(1)?,amount_minor:r.get(2)?,method:r.get(3)?,received_by:r.get(4)?,paid_at:r.get(5)?}))?;
    Ok(invoice)
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemInput {
    pub service_id: Option<String>,
    pub description: String,
    pub quantity: i64,
    pub unit_price_minor: i64,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaymentInput {
    pub amount_minor: i64,
    pub method: String,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvoiceInput {
    pub id: String,
    pub patient_id: String,
    pub appointment_id: Option<String>,
    pub practitioner_id: Option<String>,
    pub items: Vec<ItemInput>,
    pub discount_minor: i64,
    pub payment: Option<PaymentInput>,
}
fn insert_payment(
    db: &Connection,
    actor: &str,
    invoice_id: &str,
    kind: &str,
    payment: &PaymentInput,
) -> Result<()> {
    valid_method(&payment.method)?;
    db.execute("INSERT INTO invoice_payments(invoice_id,kind,amount_minor,method,received_by,paid_at) VALUES (?1,?2,?3,?4,?5,?6)",params![invoice_id,kind,payment.amount_minor,payment.method,actor,stamp(db)?]).map_err(unavailable)?;
    Ok(())
}
pub fn create(db: &mut Connection, cache: &Cache, input: InvoiceInput) -> Result<Invoice> {
    let tx = begin(db)?;
    let actor = cashier(&tx, cache)?;
    if input.id.len() != 32
        || !input
            .id
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        || input.items.is_empty()
        || input.items.len() > 50
    {
        return Err("DATA_INVALID".into());
    }
    let existing: Option<String> = tx
        .query_row(
            "SELECT patient_id FROM invoices WHERE id=?1",
            [&input.id],
            |r| r.get(0),
        )
        .optional()
        .map_err(unavailable)?;
    if let Some(patient) = existing {
        // The first answer was lost: return what was saved, never charge again.
        return if patient == input.patient_id {
            load(&tx, &input.id)
        } else {
            Err("DATA_INVALID".into())
        };
    }
    let archived: bool = tx
        .query_row(
            "SELECT archived_at IS NOT NULL FROM patients WHERE id=?1",
            [&input.patient_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(unavailable)?
        .ok_or("DATA_NOT_FOUND")?;
    if archived {
        return Err("PATIENT_ARCHIVED".into());
    }
    let practitioner: Option<String> = match (&input.appointment_id, &input.practitioner_id) {
        // The visit decides the doctor.
        (Some(appointment), _) => Some(
            tx.query_row(
                "SELECT practitioner_id FROM appointments WHERE id=?1 AND patient_id=?2",
                params![appointment, input.patient_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(unavailable)?
            .ok_or("DATA_NOT_FOUND")?,
        ),
        (None, Some(doctor)) => Some(
            tx.query_row("SELECT id FROM practitioners WHERE id=?1", [doctor], |r| {
                r.get(0)
            })
            .optional()
            .map_err(unavailable)?
            .ok_or("DATA_NOT_FOUND")?,
        ),
        (None, None) => None,
    };
    let mut subtotal = 0i64;
    let mut lines = Vec::with_capacity(input.items.len());
    for item in &input.items {
        if !(1..=999).contains(&item.quantity) || !(0..=MAX_PRICE).contains(&item.unit_price_minor)
        {
            return Err("DATA_INVALID".into());
        }
        let description = match &item.service_id {
            Some(service) => {
                let current: Option<(String, i64)> = tx
                    .query_row(
                        "SELECT name,price_minor FROM billing_services WHERE id=?1 AND is_active=1",
                        [service],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(unavailable)?;
                match current {
                    Some((name, price)) if price == item.unit_price_minor => name,
                    _ => return Err("BILLING_PRICE_CHANGED".into()),
                }
            }
            None => text(&item.description, 200, true)?,
        };
        // At most 50 * 999 * 100,000,000, far below the i64 limit.
        subtotal += item.quantity * item.unit_price_minor;
        lines.push((
            &item.service_id,
            description,
            item.quantity,
            item.unit_price_minor,
        ));
    }
    if !(0..=subtotal).contains(&input.discount_minor) {
        return Err("BILLING_DISCOUNT".into());
    }
    if let Some(payment) = &input.payment {
        if payment.amount_minor <= 0 {
            return Err("DATA_INVALID".into());
        }
        if payment.amount_minor > subtotal - input.discount_minor {
            return Err("BILLING_OVERPAID".into());
        }
    }
    tx.execute("INSERT INTO invoices(id,patient_id,appointment_id,practitioner_id,subtotal_minor,discount_minor,issued_by,issued_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",params![input.id,input.patient_id,input.appointment_id,practitioner,subtotal,input.discount_minor,actor.id,stamp(&tx)?]).map_err(unavailable)?;
    for (position, (service, description, quantity, price)) in lines.iter().enumerate() {
        tx.execute("INSERT INTO invoice_items(invoice_id,position,service_id,description,quantity,unit_price_minor) VALUES (?1,?2,?3,?4,?5,?6)",params![input.id,position as i64,service,description,quantity,price]).map_err(unavailable)?;
    }
    if let Some(payment) = &input.payment {
        insert_payment(&tx, &actor.id, &input.id, "payment", payment)?;
    }
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "billing.invoice_create",
        "invoice",
        &input.id,
        Some(
            &serde_json::json!({"patientId":input.patient_id,"itemCount":input.items.len()})
                .to_string(),
        ),
    )?;
    let invoice = load(&tx, &input.id)?;
    tx.commit().map_err(unavailable)?;
    Ok(invoice)
}
fn current(db: &Connection, invoice_id: &str, expected: i64) -> Result<Invoice> {
    let invoice = load(db, invoice_id)?;
    if invoice.revision != expected || invoice.status != "active" {
        return Err("BILLING_STALE".into());
    }
    Ok(invoice)
}
pub fn pay(
    db: &mut Connection,
    cache: &Cache,
    invoice_id: String,
    expected: i64,
    payment: PaymentInput,
) -> Result<Invoice> {
    let tx = begin(db)?;
    let actor = cashier(&tx, cache)?;
    let invoice = current(&tx, &invoice_id, expected)?;
    if payment.amount_minor <= 0 {
        return Err("DATA_INVALID".into());
    }
    if payment.amount_minor > invoice.total_minor - invoice.paid_minor {
        return Err("BILLING_OVERPAID".into());
    }
    insert_payment(&tx, &actor.id, &invoice_id, "payment", &payment)?;
    tx.execute(
        "UPDATE invoices SET revision=revision+1 WHERE id=?1",
        [&invoice_id],
    )
    .map_err(unavailable)?;
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "billing.payment_add",
        "invoice",
        &invoice_id,
        None,
    )?;
    let invoice = load(&tx, &invoice_id)?;
    tx.commit().map_err(unavailable)?;
    Ok(invoice)
}
/// Cancels the invoice and records the return of everything paid, in one step.
pub fn void(
    db: &mut Connection,
    cache: &Cache,
    invoice_id: String,
    expected: i64,
    reason: String,
    refund_method: Option<String>,
) -> Result<Invoice> {
    let tx = begin(db)?;
    let actor = admin(&tx, cache)?;
    let reason = text(&reason, 500, true)?;
    let invoice = current(&tx, &invoice_id, expected)?;
    if invoice.paid_minor > 0 {
        let method = refund_method.ok_or("BILLING_REFUND_REQUIRED")?;
        let refund = PaymentInput {
            amount_minor: invoice.paid_minor,
            method,
        };
        insert_payment(&tx, &actor.id, &invoice_id, "refund", &refund)?;
    }
    tx.execute("UPDATE invoices SET status='void',void_reason=?2,voided_by=?3,voided_at=?4,revision=revision+1 WHERE id=?1",params![invoice_id,reason,actor.id,stamp(&tx)?]).map_err(unavailable)?;
    crate::audit_event(
        &tx,
        Some(&actor.id),
        "billing.invoice_void",
        "invoice",
        &invoice_id,
        None,
    )?;
    let invoice = load(&tx, &invoice_id)?;
    tx.commit().map_err(unavailable)?;
    Ok(invoice)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatientAccount {
    pub balance_minor: i64,
    pub invoices: Vec<Invoice>,
    pub next_offset: Option<i64>,
}
pub fn patient(
    db: &mut Connection,
    cache: &Cache,
    patient_id: String,
    offset: i64,
) -> Result<PatientAccount> {
    cashier(db, cache)?;
    if offset < 0 {
        return Err("DATA_INVALID".into());
    }
    let tx = db.transaction().map_err(unavailable)?;
    let balance_minor = tx.query_row(&format!("SELECT coalesce(sum(i.subtotal_minor-i.discount_minor-{PAID}),0) FROM invoices i WHERE i.patient_id=?1 AND i.status='active'"),[&patient_id],|r|r.get(0)).map_err(unavailable)?;
    let mut ids: Vec<String> = collect(
        &tx,
        "SELECT id FROM invoices WHERE patient_id=?1 ORDER BY number DESC LIMIT 11 OFFSET ?2",
        params![patient_id, offset],
        |r| r.get(0),
    )?;
    let more = ids.len() > 10;
    ids.truncate(10);
    let invoices = ids
        .iter()
        .map(|invoice| load(&tx, invoice))
        .collect::<Result<_>>()?;
    Ok(PatientAccount {
        balance_minor,
        invoices,
        next_offset: more.then_some(offset + 10),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Debtor {
    pub patient_id: String,
    pub patient_name: String,
    pub phone: Option<String>,
    pub balance_minor: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outstanding {
    pub total_minor: i64,
    pub patient_count: i64,
    pub patients: Vec<Debtor>,
    pub next_offset: Option<i64>,
}
pub fn outstanding(db: &mut Connection, cache: &Cache, offset: i64) -> Result<Outstanding> {
    cashier(db, cache)?;
    if offset < 0 {
        return Err("DATA_INVALID".into());
    }
    let tx = db.transaction().map_err(unavailable)?;
    let owed = format!("SELECT i.patient_id AS patient_id,sum(i.subtotal_minor-i.discount_minor-{PAID}) AS balance FROM invoices i WHERE i.status='active' GROUP BY i.patient_id HAVING balance>0");
    let (total_minor, patient_count) = tx
        .query_row(
            &format!("SELECT coalesce(sum(balance),0),count(*) FROM ({owed})"),
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(unavailable)?;
    let mut patients = collect(&tx,&format!("SELECT p.id,p.full_name,p.phone,o.balance FROM ({owed}) o JOIN patients p ON p.id=o.patient_id ORDER BY o.balance DESC,p.id LIMIT ?1 OFFSET ?2"),params![PAGE+1,offset],|r|Ok(Debtor{patient_id:r.get(0)?,patient_name:r.get(1)?,phone:r.get(2)?,balance_minor:r.get(3)?}))?;
    let more = patients.len() as i64 > PAGE;
    patients.truncate(PAGE as usize);
    Ok(Outstanding {
        total_minor,
        patient_count,
        patients,
        next_offset: more.then_some(offset + PAGE),
    })
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// A payment method, or a doctor's name; `None` when an invoice has no doctor.
    pub label: Option<String>,
    pub received_minor: i64,
    pub refunded_minor: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub receipt_number: i64,
    pub invoice_number: i64,
    pub patient_id: String,
    pub patient_name: String,
    pub kind: String,
    pub amount_minor: i64,
    pub method: String,
    pub received_by: Option<String>,
    pub paid_at: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub received_minor: i64,
    pub refunded_minor: i64,
    pub invoice_count: i64,
    pub invoiced_minor: i64,
    pub discount_minor: i64,
    pub methods: Vec<Group>,
    pub practitioners: Vec<Group>,
    pub entries: Vec<Entry>,
    pub next_offset: Option<i64>,
}
pub fn collection(
    db: &mut Connection,
    cache: &Cache,
    from: String,
    to: String,
    offset: i64,
) -> Result<Collection> {
    let user = cashier(db, cache)?;
    if !valid_instant(&from) || !valid_instant(&to) || from >= to || offset < 0 {
        return Err("DATA_INVALID".into());
    }
    let days: f64 = db
        .query_row(
            "SELECT julianday(?2)-julianday(?1)",
            params![from, to],
            |r| r.get(0),
        )
        .map_err(unavailable)?;
    if days > 367.0 {
        return Err("DATA_INVALID".into());
    }
    let now = stamp(db)?;
    // Reception closes the current day only. A civil day can be longer than 24 hours.
    if user.role != "admin" && (days > 1.1 || now < from || now >= to) {
        return Err("DATA_FORBIDDEN".into());
    }
    let tx = db.transaction().map_err(unavailable)?;
    let sums = "coalesce(sum(CASE WHEN y.kind='payment' THEN y.amount_minor END),0),coalesce(sum(CASE WHEN y.kind='refund' THEN y.amount_minor END),0)";
    let range = "FROM invoice_payments y JOIN invoices i ON i.id=y.invoice_id";
    let filter = "WHERE y.paid_at>=?1 AND y.paid_at<?2";
    let group = |r: &Row<'_>| {
        Ok(Group {
            label: r.get(0)?,
            received_minor: r.get(1)?,
            refunded_minor: r.get(2)?,
        })
    };
    let (received_minor, refunded_minor) = tx
        .query_row(
            &format!("SELECT {sums} {range} {filter}"),
            params![from, to],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(unavailable)?;
    let (invoice_count,invoiced_minor,discount_minor)=tx.query_row("SELECT count(*),coalesce(sum(subtotal_minor-discount_minor),0),coalesce(sum(discount_minor),0) FROM invoices WHERE issued_at>=?1 AND issued_at<?2 AND status='active'",params![from,to],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(unavailable)?;
    let methods = collect(
        &tx,
        &format!("SELECT y.method,{sums} {range} {filter} GROUP BY y.method ORDER BY y.method"),
        params![from, to],
        group,
    )?;
    let practitioners = collect(&tx,&format!("SELECT d.display_name,{sums} {range} LEFT JOIN practitioners d ON d.id=i.practitioner_id {filter} GROUP BY i.practitioner_id ORDER BY d.display_name IS NULL,d.display_name COLLATE NOCASE,i.practitioner_id"),params![from,to],group)?;
    let mut entries = collect(&tx,&format!("SELECT y.receipt_number,i.number,p.id,p.full_name,y.kind,y.amount_minor,y.method,u.display_name,y.paid_at {range} JOIN patients p ON p.id=i.patient_id LEFT JOIN staff_users u ON u.id=y.received_by {filter} ORDER BY y.paid_at DESC,y.receipt_number DESC LIMIT ?3 OFFSET ?4"),params![from,to,PAGE+1,offset],|r|Ok(Entry{receipt_number:r.get(0)?,invoice_number:r.get(1)?,patient_id:r.get(2)?,patient_name:r.get(3)?,kind:r.get(4)?,amount_minor:r.get(5)?,method:r.get(6)?,received_by:r.get(7)?,paid_at:r.get(8)?}))?;
    let more = entries.len() as i64 > PAGE;
    entries.truncate(PAGE as usize);
    Ok(Collection {
        received_minor,
        refunded_minor,
        invoice_count,
        invoiced_minor,
        discount_minor,
        methods,
        practitioners,
        entries,
        next_offset: more.then_some(offset + PAGE),
    })
}

type App = tauri::AppHandle;
type Auth<'a> = tauri::State<'a, crate::AuthState>;
#[tauri::command]
pub fn billing_services_list(app: App, state: Auth) -> Result<Vec<Service>> {
    services(&crate::open_db(&app)?, &state.0)
}
#[tauri::command]
pub fn billing_service_save(
    app: App,
    state: Auth,
    service_id: Option<String>,
    expected_revision: Option<i64>,
    input: ServiceInput,
) -> Result<()> {
    save_service(
        &mut crate::open_db(&app)?,
        &state.0,
        service_id,
        expected_revision,
        input,
    )
}
#[tauri::command]
pub fn billing_invoice_create(app: App, state: Auth, input: InvoiceInput) -> Result<Invoice> {
    create(&mut crate::open_db(&app)?, &state.0, input)
}
#[tauri::command]
pub fn billing_payment_add(
    app: App,
    state: Auth,
    invoice_id: String,
    expected_revision: i64,
    payment: PaymentInput,
) -> Result<Invoice> {
    pay(
        &mut crate::open_db(&app)?,
        &state.0,
        invoice_id,
        expected_revision,
        payment,
    )
}
#[tauri::command]
pub fn billing_invoice_void(
    app: App,
    state: Auth,
    invoice_id: String,
    expected_revision: i64,
    reason: String,
    refund_method: Option<String>,
) -> Result<Invoice> {
    void(
        &mut crate::open_db(&app)?,
        &state.0,
        invoice_id,
        expected_revision,
        reason,
        refund_method,
    )
}
#[tauri::command]
pub fn billing_patient(
    app: App,
    state: Auth,
    patient_id: String,
    offset: i64,
) -> Result<PatientAccount> {
    patient(&mut crate::open_db(&app)?, &state.0, patient_id, offset)
}
#[tauri::command]
pub fn billing_outstanding(app: App, state: Auth, offset: i64) -> Result<Outstanding> {
    outstanding(&mut crate::open_db(&app)?, &state.0, offset)
}
#[tauri::command]
pub fn billing_collection(
    app: App,
    state: Auth,
    from: String,
    to: String,
    offset: i64,
) -> Result<Collection> {
    collection(&mut crate::open_db(&app)?, &state.0, from, to, offset)
}

#[cfg(test)]
mod tests;
