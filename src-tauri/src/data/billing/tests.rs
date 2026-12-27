use super::*;
const P: &str = "p";
const DAY: (&str, &str) = ("2000-01-01T00:00:00.000Z", "2000-12-31T00:00:00.000Z");
fn setup() -> (Connection, Cache) {
    let mut db = Connection::open_in_memory().unwrap();
    crate::database::initialize(&mut db).unwrap();
    db.execute_batch("INSERT INTO staff_users(id,username,password_hash,display_name,role,is_active,created_at,updated_at) VALUES ('admin','admin','h','Admin','admin',1,'0','0'),('desk','desk','h','Desk','receptionist',1,'0','0'),('doc','doc','h','Doc','doctor',1,'0','0');
      INSERT INTO auth_sessions VALUES ('local','admin',9999999999,'0');
      INSERT INTO practitioners(id,display_name,created_at,updated_at) VALUES ('d','Doctor','0','0'),('d2','Second','0','0');
      INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','Patient','0','0'),('q','Other','0','0');
      INSERT INTO appointments(id,patient_id,practitioner_id,starts_at,ends_at,status,created_at,updated_at) VALUES ('a','p','d','2026-01-01T10:00:00.000Z','2026-01-01T10:30:00.000Z','arrived','0','0');").unwrap();
    (db, Mutex::new(None))
}
fn act_as(db: &Connection, cache: &Cache, user: &str) {
    db.execute("UPDATE auth_sessions SET staff_user_id=?1", [user])
        .unwrap();
    *cache.lock().unwrap() = None;
}
fn line(description: &str, quantity: i64, price: i64) -> ItemInput {
    ItemInput {
        service_id: None,
        description: description.into(),
        quantity,
        unit_price_minor: price,
    }
}
fn cash(amount_minor: i64) -> PaymentInput {
    PaymentInput {
        amount_minor,
        method: "cash".into(),
    }
}
fn input(n: u32, items: Vec<ItemInput>, discount_minor: i64) -> InvoiceInput {
    InvoiceInput {
        id: format!("{n:032x}"),
        patient_id: P.into(),
        appointment_id: None,
        practitioner_id: None,
        items,
        discount_minor,
        payment: None,
    }
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn today(db: &Connection) -> (String, String) {
    db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now','-1 hour'),strftime('%Y-%m-%dT%H:%M:%fZ','now','+1 hour')",[],|r|Ok((r.get(0)?,r.get(1)?))).unwrap()
}
#[test]
fn totals_parts_and_balances_are_exact_in_piastres() {
    let (mut db, cache) = setup();
    let mut i = input(1, vec![line("كشف", 1, 30_005), line("شاش", 3, 335)], 1_010);
    i.appointment_id = Some("a".into());
    i.practitioner_id = Some("d2".into());
    i.payment = Some(cash(10_000));
    let v = create(&mut db, &cache, i).unwrap();
    assert_eq!(
        (v.subtotal_minor, v.total_minor, v.paid_minor, v.number),
        (31_010, 30_000, 10_000, 1)
    );
    assert_eq!(v.practitioner_name.as_deref(), Some("Doctor"));
    let v = pay(&mut db, &cache, v.id, v.revision, cash(19_999)).unwrap();
    assert_eq!(
        pay(&mut db, &cache, v.id.clone(), v.revision, cash(2)).unwrap_err(),
        "BILLING_OVERPAID"
    );
    assert_eq!(
        patient(&mut db, &cache, P.into(), 0).unwrap().balance_minor,
        1
    );
    let o = outstanding(&mut db, &cache, 0).unwrap();
    assert_eq!((o.total_minor, o.patient_count), (1, 1));
    let v = pay(&mut db, &cache, v.id, v.revision, cash(1)).unwrap();
    assert_eq!((v.paid_minor, v.payments.len()), (30_000, 3));
    assert_eq!(outstanding(&mut db, &cache, 0).unwrap().patient_count, 0);
}
#[test]
fn repeated_and_stale_requests_never_move_money_twice() {
    let (mut db, cache) = setup();
    let mut i = input(1, vec![line("x", 1, 500)], 0);
    i.payment = Some(cash(200));
    let first = create(&mut db, &cache, i.clone()).unwrap();
    assert_eq!(create(&mut db, &cache, i.clone()).unwrap(), first);
    assert_eq!(
        (count(&db, "invoices"), count(&db, "invoice_payments")),
        (1, 1)
    );
    i.patient_id = "q".into();
    assert_eq!(create(&mut db, &cache, i).unwrap_err(), "DATA_INVALID");
    pay(&mut db, &cache, first.id.clone(), first.revision, cash(100)).unwrap();
    assert_eq!(
        pay(&mut db, &cache, first.id.clone(), first.revision, cash(100)).unwrap_err(),
        "BILLING_STALE"
    );
    assert_eq!(
        void(
            &mut db,
            &cache,
            first.id,
            first.revision,
            "r".into(),
            Some("cash".into())
        )
        .unwrap_err(),
        "BILLING_STALE"
    );
    assert_eq!(count(&db, "invoice_payments"), 2);
}
#[test]
fn cancelling_returns_what_was_paid_and_the_day_matches_the_money_left() {
    let (mut db, cache) = setup();
    let mut i = input(1, vec![line("x", 1, 500)], 0);
    i.payment = Some(cash(300));
    let wrong = create(&mut db, &cache, i.clone()).unwrap();
    i.id = format!("{:032x}", 2);
    i.practitioner_id = Some("d".into());
    i.discount_minor = 100;
    i.payment = Some(PaymentInput {
        amount_minor: 250,
        method: "instapay".into(),
    });
    create(&mut db, &cache, i).unwrap();
    assert_eq!(
        void(&mut db, &cache, wrong.id.clone(), 1, "خطأ".into(), None).unwrap_err(),
        "BILLING_REFUND_REQUIRED"
    );
    assert_eq!(
        void(
            &mut db,
            &cache,
            wrong.id.clone(),
            1,
            "  ".into(),
            Some("cash".into())
        )
        .unwrap_err(),
        "DATA_INVALID"
    );
    let v = void(
        &mut db,
        &cache,
        wrong.id.clone(),
        1,
        "خطأ".into(),
        Some("cash".into()),
    )
    .unwrap();
    assert_eq!((v.status.as_str(), v.paid_minor), ("void", 0));
    assert_eq!(
        pay(&mut db, &cache, wrong.id, v.revision, cash(1)).unwrap_err(),
        "BILLING_STALE"
    );
    let (from, to) = today(&db);
    let c = collection(&mut db, &cache, from, to, 0).unwrap();
    assert_eq!((c.received_minor, c.refunded_minor), (550, 300));
    assert_eq!(
        (c.invoice_count, c.invoiced_minor, c.discount_minor),
        (1, 400, 100)
    );
    let group = |label: Option<&str>, received_minor, refunded_minor| Group {
        label: label.map(String::from),
        received_minor,
        refunded_minor,
    };
    assert_eq!(
        c.methods,
        [
            group(Some("cash"), 300, 300),
            group(Some("instapay"), 250, 0)
        ]
    );
    assert_eq!(
        c.practitioners,
        [group(Some("Doctor"), 250, 0), group(None, 300, 300)]
    );
    assert_eq!(c.entries.len(), 3);
    assert_eq!(
        patient(&mut db, &cache, P.into(), 0).unwrap().balance_minor,
        150
    );
}
#[test]
fn roles_are_enforced_by_every_command() {
    let (mut db, cache) = setup();
    let v = create(&mut db, &cache, input(1, vec![line("x", 1, 500)], 0)).unwrap();
    let service = ServiceInput {
        name: "كشف".into(),
        price_minor: 1,
        is_active: true,
    };
    let (from, to) = today(&db);
    act_as(&db, &cache, "doc");
    let denied = "DATA_FORBIDDEN";
    assert_eq!(services(&db, &cache).unwrap_err(), denied);
    assert_eq!(
        create(&mut db, &cache, input(2, vec![line("x", 1, 1)], 0)).unwrap_err(),
        denied
    );
    assert_eq!(
        pay(&mut db, &cache, v.id.clone(), 1, cash(1)).unwrap_err(),
        denied
    );
    assert_eq!(patient(&mut db, &cache, P.into(), 0).unwrap_err(), denied);
    assert_eq!(outstanding(&mut db, &cache, 0).unwrap_err(), denied);
    assert_eq!(
        collection(&mut db, &cache, from.clone(), to.clone(), 0).unwrap_err(),
        denied
    );
    act_as(&db, &cache, "desk");
    assert_eq!(
        save_service(&mut db, &cache, None, None, service).unwrap_err(),
        denied
    );
    assert_eq!(
        void(&mut db, &cache, v.id.clone(), 1, "r".into(), None).unwrap_err(),
        denied
    );
    assert_eq!(
        collection(&mut db, &cache, DAY.0.into(), DAY.1.into(), 0).unwrap_err(),
        denied
    );
    assert_eq!(
        collection(&mut db, &cache, DAY.0.into(), to.clone(), 0).unwrap_err(),
        "DATA_INVALID"
    );
    collection(&mut db, &cache, from, to, 0).unwrap();
    pay(&mut db, &cache, v.id, 1, cash(1)).unwrap();
    db.execute("DELETE FROM auth_sessions", []).unwrap();
    *cache.lock().unwrap() = None;
    assert_eq!(services(&db, &cache).unwrap_err(), "DATA_UNAUTHENTICATED");
}
#[test]
fn listed_prices_must_be_current_and_old_invoices_keep_theirs() {
    let (mut db, cache) = setup();
    let price = |price_minor, is_active| ServiceInput {
        name: "كشف".into(),
        price_minor,
        is_active,
    };
    save_service(&mut db, &cache, None, None, price(20_000, true)).unwrap();
    assert_eq!(
        save_service(&mut db, &cache, None, None, price(1, true)).unwrap_err(),
        "BILLING_SERVICE_EXISTS"
    );
    let s = services(&db, &cache).unwrap().remove(0);
    let listed = |unit| ItemInput {
        service_id: Some(s.id.clone()),
        description: "ignored".into(),
        quantity: 1,
        unit_price_minor: unit,
    };
    let v = create(&mut db, &cache, input(1, vec![listed(20_000)], 0)).unwrap();
    assert_eq!(v.items[0].description, "كشف");
    save_service(
        &mut db,
        &cache,
        Some(s.id.clone()),
        Some(1),
        price(25_000, true),
    )
    .unwrap();
    assert_eq!(
        save_service(&mut db, &cache, Some(s.id.clone()), Some(1), price(1, true)).unwrap_err(),
        "BILLING_STALE"
    );
    assert_eq!(
        create(&mut db, &cache, input(2, vec![listed(20_000)], 0)).unwrap_err(),
        "BILLING_PRICE_CHANGED"
    );
    save_service(
        &mut db,
        &cache,
        Some(s.id.clone()),
        Some(2),
        price(25_000, false),
    )
    .unwrap();
    assert_eq!(
        create(&mut db, &cache, input(2, vec![listed(25_000)], 0)).unwrap_err(),
        "BILLING_PRICE_CHANGED"
    );
    assert_eq!(
        patient(&mut db, &cache, P.into(), 0).unwrap().invoices[0].total_minor,
        20_000
    );
}
#[test]
fn invalid_invoices_leave_nothing_behind() {
    let (mut db, cache) = setup();
    let ok = || input(1, vec![line("x", 1, 500)], 0);
    let mut cases = vec![];
    let mut add = |change: &dyn Fn(&mut InvoiceInput), code: &'static str| {
        let mut i = ok();
        change(&mut i);
        cases.push((i, code));
    };
    add(&|i| i.items.clear(), "DATA_INVALID");
    add(&|i| i.id = "short".into(), "DATA_INVALID");
    add(&|i| i.items[0].quantity = 0, "DATA_INVALID");
    add(&|i| i.items[0].unit_price_minor = -1, "DATA_INVALID");
    add(
        &|i| i.items[0].unit_price_minor = MAX_PRICE + 1,
        "DATA_INVALID",
    );
    add(&|i| i.items[0].description = " ".into(), "DATA_INVALID");
    add(&|i| i.discount_minor = 501, "BILLING_DISCOUNT");
    add(&|i| i.discount_minor = -1, "BILLING_DISCOUNT");
    add(&|i| i.payment = Some(cash(501)), "BILLING_OVERPAID");
    add(&|i| i.payment = Some(cash(0)), "DATA_INVALID");
    add(
        &|i| {
            i.payment = Some(PaymentInput {
                amount_minor: 1,
                method: "gold".into(),
            })
        },
        "DATA_INVALID",
    );
    add(&|i| i.patient_id = "none".into(), "DATA_NOT_FOUND");
    add(
        &|i| {
            i.patient_id = "q".into();
            i.appointment_id = Some("a".into())
        },
        "DATA_NOT_FOUND",
    );
    add(
        &|i| i.practitioner_id = Some("none".into()),
        "DATA_NOT_FOUND",
    );
    for (i, code) in cases {
        assert_eq!(create(&mut db, &cache, i).unwrap_err(), code);
    }
    for table in ["invoices", "invoice_items", "invoice_payments", "audit_log"] {
        assert_eq!(count(&db, table), 0, "{table}");
    }
    db.execute("UPDATE patients SET archived_at='0'", [])
        .unwrap();
    assert_eq!(
        create(&mut db, &cache, ok()).unwrap_err(),
        "PATIENT_ARCHIVED"
    );
}
#[test]
fn bulk_deletion_keeps_invoices_without_visits_and_never_reuses_numbers() {
    let (mut db, cache) = setup();
    let mut i = input(1, vec![line("x", 1, 500)], 0);
    i.appointment_id = Some("a".into());
    i.payment = Some(cash(500));
    create(&mut db, &cache, i).unwrap();
    crate::delete_clinic_data_core(&mut db, &cache, "practitioners").unwrap();
    let v = patient(&mut db, &cache, P.into(), 0)
        .unwrap()
        .invoices
        .remove(0);
    assert_eq!(
        (v.appointment_id, v.practitioner_name, v.paid_minor),
        (None, None, 500)
    );
    crate::delete_clinic_data_core(&mut db, &cache, "patients").unwrap();
    for table in ["patients", "invoices", "invoice_items", "invoice_payments"] {
        assert_eq!(count(&db, table), 0, "{table}");
    }
    db.execute_batch(
        "INSERT INTO patients(id,full_name,created_at,updated_at) VALUES ('p','New','0','0')",
    )
    .unwrap();
    let mut i = input(3, vec![line("x", 1, 5)], 0);
    i.payment = Some(cash(5));
    let v = create(&mut db, &cache, i).unwrap();
    assert_eq!((v.number, v.payments[0].receipt_number), (2, 2));
    let details: String = db.query_row("SELECT group_concat(coalesce(details_json,'')) FROM audit_log WHERE action LIKE 'billing.%'", [], |r| r.get(0)).unwrap();
    assert!(!details.contains("inor"));
}
#[test]
fn lists_are_paged() {
    let (mut db, cache) = setup();
    for n in 1..=12 {
        let mut i = input(n, vec![line("x", 1, 500)], 0);
        i.payment = Some(cash(1));
        create(&mut db, &cache, i).unwrap();
    }
    let first = patient(&mut db, &cache, P.into(), 0).unwrap();
    assert_eq!(
        (
            first.invoices.len(),
            first.next_offset,
            first.invoices[0].number
        ),
        (10, Some(10), 12)
    );
    let second = patient(&mut db, &cache, P.into(), 10).unwrap();
    assert_eq!(
        (
            second.invoices.len(),
            second.next_offset,
            second.balance_minor
        ),
        (2, None, first.balance_minor)
    );
}
