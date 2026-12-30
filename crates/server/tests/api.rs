use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use jajanku_server::{app, ensure_seller, AppState, Config, Store};
use serde_json::{json, Value};
use tower::ServiceExt;

const TOKEN: &str = "buyer-token-aaaaaaaa";
const OTHER: &str = "buyer-token-bbbbbbbb";

fn router() -> Router {
    let store = Store::memory().expect("db memori");
    ensure_seller(&store, "penjual", Some("rahasia-123")).expect("akun");
    app(AppState::new(
        store,
        Config {
            tz_hours: 7,
            cookie_secure: false,
            static_dir: "/nonexistent".into(),
        },
    ))
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Option<String>, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        req = req.header("x-buyer-token", t);
    }
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .expect("request");
    let res = app.clone().oneshot(req).await.expect("response");
    let status = res.status();
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    (
        status,
        set_cookie,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn login(app: &Router) -> String {
    let (st, cookie, _) = call(
        app,
        "POST",
        "/api/login",
        None,
        None,
        Some(json!({"user":"penjual","password":"rahasia-123"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let cookie = cookie.expect("cookie");
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
    cookie.split(';').next().expect("pasangan").to_string()
}

fn cash_order(menu: &str, price: i64) -> Value {
    json!({"buyerName":"Budi","pickupTime":"Jam Istirahat 1 (09:30)","paymentMethod":"Tunai","items":[{"menuId":menu,"price":price,"qty":2,"note":"pedas"}]})
}

#[tokio::test]
async fn seller_routes_need_login() {
    let app = router();
    let menu = json!({"name":"X","category":"Minuman","price":1000,"image":"","inStock":true});
    let cases = [
        ("POST", "/api/menus", Some(menu.clone())),
        ("PUT", "/api/menus/menu-1", Some(menu)),
        (
            "PATCH",
            "/api/menus/menu-1/stock",
            Some(json!({"inStock":false})),
        ),
        ("DELETE", "/api/menus/menu-1", None),
        ("POST", "/api/reset", None),
        (
            "PUT",
            "/api/qris",
            Some(json!({"image":"data:image/png;base64,AA"})),
        ),
        ("DELETE", "/api/qris", None),
        ("GET", "/api/report", None),
        ("POST", "/api/orders/CGO-1/refund-done", None),
    ];
    for (m, u, body) in cases {
        let (st, _, _) = call(&app, m, u, None, None, body).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{m} {u}");
    }
    let (st, _, _) = call(
        &app,
        "PATCH",
        "/api/orders/CGO-1/status",
        None,
        None,
        Some(json!({"status":"Selesai"})),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn wrong_password_rejected_then_locked_out() {
    let app = router();
    for _ in 0..5 {
        let (st, _, _) = call(
            &app,
            "POST",
            "/api/login",
            None,
            None,
            Some(json!({"user":"penjual","password":"salah"})),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/login",
        None,
        None,
        Some(json!({"user":"penjual","password":"rahasia-123"})),
    )
    .await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn full_order_lifecycle_and_privacy() {
    let app = router();
    let (_, _, state) = call(&app, "GET", "/api/state", Some(TOKEN), None, None).await;
    assert_eq!(state["menus"].as_array().map(Vec::len), Some(8));
    assert_eq!(state["sellerAuthed"], false);

    let (st, _, order) = call(
        &app,
        "POST",
        "/api/orders",
        Some(TOKEN),
        None,
        Some(cash_order("menu-1", 15000)),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(
        (order["id"].as_str(), order["total"].as_i64()),
        (Some("CGO-1"), Some(30000))
    );

    // pembeli lain tidak melihat pesanan ini dan tidak bisa membatalkannya
    let (_, _, other) = call(&app, "GET", "/api/state", Some(OTHER), None, None).await;
    assert_eq!(other["orders"].as_array().map(Vec::len), Some(0));
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/orders/CGO-1/cancel",
        Some(OTHER),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let cookie = login(&app).await;
    let (_, _, seller) = call(&app, "GET", "/api/state", None, Some(&cookie), None).await;
    assert_eq!(seller["orders"].as_array().map(Vec::len), Some(1));
    assert_eq!(seller["sellerAuthed"], true);

    for status in ["Sedang Disiapkan", "Siap Diambil", "Selesai"] {
        let (st, _, o) = call(
            &app,
            "PATCH",
            "/api/orders/CGO-1/status",
            None,
            Some(&cookie),
            Some(json!({"status": status})),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(o["status"], status);
    }
    let (_, _, done) = call(&app, "GET", "/api/state", None, Some(&cookie), None).await;
    assert_eq!(done["orders"][0]["paymentStatus"], "Lunas");

    let (st, _, r) = call(
        &app,
        "POST",
        "/api/orders/CGO-1/items/0/review",
        Some(TOKEN),
        None,
        Some(json!({"rating":5,"comment":" enak "})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(r["menu"]["reviews"][0]["comment"], "enak");
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/orders/CGO-1/items/0/review",
        Some(TOKEN),
        None,
        Some(json!({"rating":5})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _, rep) = call(&app, "GET", "/api/report", None, Some(&cookie), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (rep["paidTotal"].as_i64(), rep["paidCount"].as_u64()),
        (Some(30000), Some(1))
    );
    assert_eq!(rep["best"]["name"], "Nasi Goreng Spesial");
}

#[tokio::test]
async fn checkout_rejects_stale_cart_and_bad_input() {
    let app = router();
    let (st, _, b) = call(
        &app,
        "POST",
        "/api/orders",
        Some(TOKEN),
        None,
        Some(cash_order("menu-1", 14000)),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert!(b["issues"][0]
        .as_str()
        .is_some_and(|m| m.contains("berubah")));
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/orders",
        Some(TOKEN),
        None,
        Some(cash_order("menu-8", 6000)),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/orders",
        None,
        None,
        Some(cash_order("menu-1", 15000)),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/orders",
        Some("pendek"),
        None,
        Some(cash_order("menu-1", 15000)),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/orders",
        Some(TOKEN),
        None,
        Some(json!({"nope":1})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let mut bad = cash_order("menu-1", 15000);
    bad["buyerName"] = json!("A");
    let (st, _, _) = call(&app, "POST", "/api/orders", Some(TOKEN), None, Some(bad)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn qris_cancel_refund_flow_and_proof_privacy() {
    let app = router();
    let mut o = cash_order("menu-5", 4000);
    o["paymentMethod"] = json!("QRIS");
    o["paymentProof"] = json!("data:image/png;base64,AAAA");
    let (st, _, order) = call(&app, "POST", "/api/orders", Some(TOKEN), None, Some(o)).await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(
        (
            order["status"].as_str(),
            order["hasProof"].as_bool(),
            order["paymentProof"].as_str()
        ),
        (Some("Sedang Disiapkan"), Some(true), Some(""))
    );

    let (st, _, _) = call(
        &app,
        "GET",
        "/api/orders/CGO-1/proof",
        Some(OTHER),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _, p) = call(
        &app,
        "GET",
        "/api/orders/CGO-1/proof",
        Some(TOKEN),
        None,
        None,
    )
    .await;
    assert_eq!(
        (st, p["paymentProof"].as_str()),
        (StatusCode::OK, Some("data:image/png;base64,AAAA"))
    );

    let (st, _, c) = call(
        &app,
        "POST",
        "/api/orders/CGO-1/cancel",
        Some(TOKEN),
        None,
        None,
    )
    .await;
    assert_eq!(
        (st, c["paymentStatus"].as_str(), c["cancelledBy"].as_str()),
        (
            StatusCode::OK,
            Some("Menunggu Pengembalian Dana"),
            Some("Pembeli")
        )
    );

    let cookie = login(&app).await;
    let (st, _, r) = call(
        &app,
        "POST",
        "/api/orders/CGO-1/refund-done",
        None,
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(
        (st, r["paymentStatus"].as_str()),
        (StatusCode::OK, Some("Dana Dikembalikan"))
    );
    let (st, _, _) = call(
        &app,
        "POST",
        "/api/orders/CGO-1/refund-done",
        None,
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
}

#[tokio::test]
async fn menu_crud_qris_reset_and_logout() {
    let app = router();
    let cookie = login(&app).await;
    let menu = json!({"name":" Bakso ","category":"Makanan Berat","price":12000,"image":"","inStock":true});
    let (st, _, m) = call(
        &app,
        "POST",
        "/api/menus",
        None,
        Some(&cookie),
        Some(menu.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let id = m["id"].as_str().expect("id").to_string();
    assert!(id.starts_with("menu-"));

    let (_, _, s) = call(&app, "GET", "/api/state", None, None, None).await;
    assert_eq!(s["menus"][0]["id"], id.as_str(), "menu baru di depan");

    let mut cheap = menu.clone();
    cheap["price"] = json!(499);
    let (st, _, _) = call(
        &app,
        "PUT",
        &format!("/api/menus/{id}"),
        None,
        Some(&cookie),
        Some(cheap),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _, p) = call(
        &app,
        "PATCH",
        &format!("/api/menus/{id}/stock"),
        None,
        Some(&cookie),
        Some(json!({"inStock":false})),
    )
    .await;
    assert_eq!((st, p["inStock"].as_bool()), (StatusCode::OK, Some(false)));
    let (st, _, _) = call(
        &app,
        "DELETE",
        &format!("/api/menus/{id}"),
        None,
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (st, _, _) = call(
        &app,
        "DELETE",
        &format!("/api/menus/{id}"),
        None,
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _, _) = call(
        &app,
        "PUT",
        "/api/qris",
        None,
        Some(&cookie),
        Some(json!({"image":"javascript:1"})),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _, _) = call(
        &app,
        "PUT",
        "/api/qris",
        None,
        Some(&cookie),
        Some(json!({"image":"data:image/png;base64,AAAA"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, _, s) = call(&app, "GET", "/api/state", None, None, None).await;
    assert_eq!(s["qris"], "data:image/png;base64,AAAA");

    call(
        &app,
        "POST",
        "/api/orders",
        Some(TOKEN),
        None,
        Some(cash_order("menu-1", 15000)),
    )
    .await;
    let (st, _, _) = call(&app, "POST", "/api/reset", None, Some(&cookie), None).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (_, _, s) = call(&app, "GET", "/api/state", None, Some(&cookie), None).await;
    assert_eq!(
        (
            s["menus"].as_array().map(Vec::len),
            s["orders"].as_array().map(Vec::len),
            s["qris"].is_null()
        ),
        (Some(8), Some(0), true)
    );
    let (_, _, o) = call(
        &app,
        "POST",
        "/api/orders",
        Some(TOKEN),
        None,
        Some(cash_order("menu-1", 15000)),
    )
    .await;
    assert_eq!(o["id"], "CGO-1", "nomor pesanan mulai lagi dari 1");

    let (st, _, _) = call(&app, "POST", "/api/logout", None, Some(&cookie), None).await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let (st, _, _) = call(&app, "POST", "/api/reset", None, Some(&cookie), None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}
