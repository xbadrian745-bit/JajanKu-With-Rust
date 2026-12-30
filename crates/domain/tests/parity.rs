//! Paritas dengan JS asli. `golden.json` direkam dengan menjalankan halaman
//! `jajanku-saklar-kaca.html` di Chrome (skrip oracle.js), bukan ditulis tangan.

use jajanku_domain::*;
use serde_json::{json, Value};

fn golden() -> Value {
    serde_json::from_str(include_str!("golden.json")).expect("golden.json valid")
}

fn find<'a>(orders: &'a mut [Order], id: &str) -> &'a mut Order {
    orders.iter_mut().find(|o| o.id == id).expect("pesanan ada")
}

#[test]
fn replay_matches_js_oracle() {
    let g = golden();
    let js_orders = g["orders"].as_array().expect("orders");
    let date_key = js_orders[0]["dateKey"]
        .as_str()
        .expect("dateKey")
        .to_string();
    let time = js_orders[0]["createdAt"]
        .as_str()
        .expect("createdAt")
        .to_string();

    let mut menus = seed_menus();
    let mut orders: Vec<Order> = vec![];
    for (i, sc) in g["scenarios"]
        .as_array()
        .expect("scenarios")
        .iter()
        .enumerate()
    {
        let req = NewOrder {
            buyer_name: sc["buyerName"].as_str().unwrap_or_default().into(),
            pickup_time: sc["pickupTime"].as_str().unwrap_or_default().into(),
            payment_method: sc["paymentMethod"].as_str().unwrap_or_default().into(),
            payment_proof: String::new(),
            items: sc["cart"]
                .as_array()
                .expect("cart")
                .iter()
                .map(|c| NewItem {
                    menu_id: c["menuId"].as_str().unwrap_or_default().into(),
                    price: c["price"].as_i64().unwrap_or_default(),
                    qty: c["qty"].as_u64().unwrap_or_default() as u32,
                    note: c["note"].as_str().unwrap_or_default().into(),
                    name: None,
                })
                .collect(),
        };
        let o = build_order(
            &menus,
            &req,
            i as u64 + 1,
            &Stamp {
                time: time.clone(),
                date_key: date_key.clone(),
            },
        )
        .expect("checkout");
        orders.insert(0, o);
    }

    buyer_cancel(find(&mut orders, "CGO-3")).expect("buyer cancel");
    for st in ["Sedang Disiapkan", "Siap Diambil", "Selesai"] {
        set_status(find(&mut orders, "CGO-1"), st).expect("status");
    }
    set_status(find(&mut orders, "CGO-2"), "Dibatalkan").expect("seller cancel");
    confirm_refund(find(&mut orders, "CGO-2")).expect("refund");
    let idx = orders.iter().position(|o| o.id == "CGO-1").expect("CGO-1");
    add_review(
        &mut menus,
        &mut orders[idx],
        0,
        4,
        " mantap ",
        "rev-x".into(),
        &date_key,
    )
    .expect("review");

    // Bandingkan JSON pesanan, abaikan urutan kunci.
    let rust_orders = serde_json::to_value(&orders).expect("serialize");
    assert_eq!(rust_orders, g["orders"], "pesanan Rust sama dengan JS");

    // Menu: sama persis kecuali id ulasan yang acak di kedua sisi.
    let mut rust_menus = serde_json::to_value(&menus).expect("serialize");
    let mut js_menus = g["menus"].clone();
    for m in [&mut rust_menus, &mut js_menus] {
        for menu in m.as_array_mut().expect("menus") {
            for r in menu["reviews"].as_array_mut().expect("reviews") {
                r["id"] = json!("-");
            }
        }
    }
    assert_eq!(rust_menus, js_menus, "menu Rust sama dengan JS");

    // Laporan: angka sama dengan teks kartu statistik yang tampil di JS.
    let r = report(&orders, &date_key);
    let stats = g["stats"]
        .as_str()
        .expect("stats")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        stats.contains(&format!(
            "{} {} pesanan",
            rupiah(r.paid_total),
            r.paid_count
        )),
        "dibayar: {stats}"
    );
    assert!(
        stats.contains(&format!(
            "{} {} pesanan tunai",
            rupiah(r.unpaid_total),
            r.unpaid_count
        )),
        "belum dibayar"
    );
    assert!(
        stats.contains(&format!(
            "{} pesanan {} menunggu konfirmasi",
            r.active, r.waiting
        )),
        "diproses"
    );
    let best = r.best.expect("terlaris");
    assert!(
        stats.contains(&format!("{} {} porsi dipesan", best.name, best.qty)),
        "terlaris"
    );
}
