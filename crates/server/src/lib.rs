//! Server HTTP JajanKu: Axum + SQLite. Aturan bisnis ada di `jajanku-domain`.

pub mod db;
pub mod error;

use axum::async_trait;
use axum::extract::{DefaultBodyLimit, FromRequest, Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use chrono::{FixedOffset, Offset, Utc};
use error::ApiError;
use jajanku_domain as domain;
use jajanku_domain::{DomainError, Menu, MenuInput, NewOrder, Order, Stamp};
use rand::{Rng, RngCore};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

pub use db::Store;

const SESSION_COOKIE: &str = "jajanku_session";
const SESSION_SECS: i64 = 8 * 3600;
const MAX_FAILS: usize = 5;
const FAIL_WINDOW: Duration = Duration::from_secs(60);
const BODY_LIMIT: usize = 8 * 1024 * 1024;

pub struct Config {
    pub tz_hours: i32,
    pub cookie_secure: bool,
    pub static_dir: String,
}

pub struct AppState {
    pub store: Store,
    pub config: Config,
    fails: Mutex<VecDeque<Instant>>,
}

pub type Shared = Arc<AppState>;

impl AppState {
    pub fn new(store: Store, config: Config) -> Shared {
        Arc::new(Self {
            store,
            config,
            fails: Mutex::new(VecDeque::new()),
        })
    }

    fn stamp(&self) -> Stamp {
        let offset =
            FixedOffset::east_opt(self.config.tz_hours * 3600).unwrap_or_else(|| Utc.fix());
        let now = Utc::now().with_timezone(&offset);
        Stamp {
            time: now.format("%H.%M").to_string(),
            date_key: now.format("%Y-%m-%d").to_string(),
        }
    }
}

// ===== Util =====

fn base36(mut n: u128) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = vec![];
    while n > 0 {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    out.into_iter().map(char::from).collect()
}

fn new_id(prefix: &str) -> String {
    let ms = Utc::now().timestamp_millis().max(0) as u128;
    let mut rng = rand::thread_rng();
    let tail: String = (0..4)
        .map(|_| base36(u128::from(rng.gen_range(0u8..36))))
        .collect();
    format!("{prefix}-{}{tail}", base36(ms))
}

fn sha256_hex(input: &str) -> String {
    Sha256::digest(input.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn now_secs() -> i64 {
    Utc::now().timestamp()
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|part| {
        let (k, v) = part.trim().split_once('=')?;
        (k == name).then(|| v.to_string())
    })
}

fn is_seller(state: &AppState, headers: &HeaderMap) -> Result<bool, ApiError> {
    let Some(token) = cookie_value(headers, SESSION_COOKIE) else {
        return Ok(false);
    };
    let hash = sha256_hex(&token);
    state.store.with(|c| {
        let expires: Option<i64> = rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT expires FROM sessions WHERE hash = ?1",
            [&hash],
            |r| r.get(0),
        ))?;
        Ok(expires.is_some_and(|e| e > now_secs()))
    })
}

fn require_seller(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    if is_seller(state, headers)? {
        Ok(())
    } else {
        Err(ApiError::Unauthorized)
    }
}

/// Token pembeli dibuat browser. Hanya huruf, angka, dan strip, 16 sampai 64 karakter.
fn buyer_token(headers: &HeaderMap) -> Option<String> {
    let t = headers.get("x-buyer-token")?.to_str().ok()?;
    let ok =
        (16..=64).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then(|| t.to_string())
}

fn require_buyer(headers: &HeaderMap) -> Result<String, ApiError> {
    buyer_token(headers).ok_or_else(|| ApiError::BadRequest("Token pembeli tidak valid.".into()))
}

/// Daftar pesanan tidak memuat bukti bayar (besar); ambil lewat `/proof`.
fn public_order(order: &Order) -> Result<Value, ApiError> {
    let mut v = serde_json::to_value(order)?;
    if let Some(map) = v.as_object_mut() {
        map.insert(
            "hasProof".into(),
            Value::Bool(!order.payment_proof.is_empty()),
        );
        map.insert("paymentProof".into(), Value::String(String::new()));
    }
    Ok(v)
}

pub struct ApiJson<T>(pub T);

#[async_trait]
impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(v)) => Ok(Self(v)),
            Err(_) => Err(ApiError::BadRequest("Permintaan tidak valid.".into())),
        }
    }
}

// ===== Router =====

pub fn app(state: Shared) -> Router {
    let api = Router::new()
        .route("/state", get(get_state))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/report", get(get_report))
        .route("/orders", post(create_order))
        .route("/orders/:id/status", patch(set_status))
        .route("/orders/:id/cancel", post(cancel_order))
        .route("/orders/:id/refund-done", post(refund_done))
        .route("/orders/:id/proof", get(get_proof))
        .route("/orders/:id/items/:index/review", post(add_review))
        .route("/menus", post(create_menu))
        .route("/menus/:id", put(update_menu).delete(delete_menu))
        .route("/menus/:id/stock", patch(set_stock))
        .route("/qris", put(put_qris).delete(delete_qris))
        .route("/reset", post(reset))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ));

    let static_dir = state.config.static_dir.clone();
    let headers = [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "same-origin"),
    ];
    let mut router = Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new(static_dir))
        .with_state(state);
    for (name, value) in headers {
        router = router.layer(SetResponseHeaderLayer::overriding(
            name,
            HeaderValue::from_static(value),
        ));
    }
    router
}

// ===== Handlers =====

async fn get_state(State(s): State<Shared>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let seller = is_seller(&s, &headers)?;
    let token = buyer_token(&headers);
    let (menus, orders, qris) = s.store.with(|c| {
        let orders = if seller {
            db::list_orders(c, None)?
        } else {
            match &token {
                Some(t) => db::list_orders(c, Some(t))?,
                None => vec![],
            }
        };
        Ok((db::load_menus(c)?, orders, db::kv_get(c, "qris")?))
    })?;
    let orders = orders
        .iter()
        .map(public_order)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(
        json!({ "menus": menus, "orders": orders, "qris": qris, "sellerAuthed": seller }),
    ))
}

#[derive(Deserialize)]
struct LoginBody {
    user: String,
    password: String,
}

async fn login(
    State(s): State<Shared>,
    ApiJson(body): ApiJson<LoginBody>,
) -> Result<Response, ApiError> {
    {
        let mut fails = s.fails.lock().unwrap_or_else(|e| e.into_inner());
        while fails.front().is_some_and(|t| t.elapsed() > FAIL_WINDOW) {
            fails.pop_front();
        }
        if fails.len() >= MAX_FAILS {
            return Err(ApiError::TooManyAttempts);
        }
    }
    let creds = s
        .store
        .with(|c| Ok((db::kv_get(c, "seller_user")?, db::kv_get(c, "seller_hash")?)))?;
    let (Some(user), Some(hash)) = creds else {
        return Err(ApiError::Unauthorized);
    };
    let password = body.password.clone();
    let password_ok = tokio::task::spawn_blocking(move || auth::verify(&hash, &password))
        .await
        .map_err(|e| ApiError::Internal(format!("join: {e}")))?;
    if !(password_ok && body.user.trim().eq_ignore_ascii_case(&user)) {
        s.fails
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(Instant::now());
        return Err(ApiError::Unauthorized);
    }

    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    s.store.with(|c| {
        c.execute("DELETE FROM sessions WHERE expires < ?1", [now_secs()])?;
        c.execute(
            "INSERT INTO sessions(hash, expires) VALUES(?1, ?2)",
            rusqlite::params![sha256_hex(&token), now_secs() + SESSION_SECS],
        )?;
        Ok(())
    })?;
    let secure = if s.config.cookie_secure {
        "; Secure"
    } else {
        ""
    };
    let cookie = format!("{SESSION_COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={SESSION_SECS}{secure}");
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response())
}

async fn logout(State(s): State<Shared>, headers: HeaderMap) -> Result<Response, ApiError> {
    if let Some(token) = cookie_value(&headers, SESSION_COOKIE) {
        s.store.with(|c| {
            c.execute("DELETE FROM sessions WHERE hash = ?1", [sha256_hex(&token)])?;
            Ok(())
        })?;
    }
    let cookie = format!("{SESSION_COOKIE}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0");
    Ok(([(header::SET_COOKIE, cookie)], StatusCode::NO_CONTENT).into_response())
}

async fn get_report(
    State(s): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<domain::Report>, ApiError> {
    require_seller(&s, &headers)?;
    let orders = s.store.with(|c| db::list_orders(c, None))?;
    Ok(Json(domain::report(&orders, &s.stamp().date_key)))
}

async fn create_order(
    State(s): State<Shared>,
    headers: HeaderMap,
    ApiJson(req): ApiJson<NewOrder>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let token = require_buyer(&headers)?;
    let stamp = s.stamp();
    let order = s.store.tx(|c| {
        let menus = db::load_menus(c)?;
        let seq = db::next_seq(c)?;
        let order = domain::build_order(&menus, &req, seq, &stamp)?;
        db::insert_order(c, seq, &order, &token)?;
        Ok(order)
    })?;
    Ok((StatusCode::CREATED, Json(public_order(&order)?)))
}

#[derive(Deserialize)]
struct StatusBody {
    status: String,
}

fn order_or_404(c: &rusqlite::Connection, id: &str) -> Result<(Order, String), ApiError> {
    db::load_order(c, id)?.ok_or_else(|| ApiError::NotFound("Pesanan tidak ditemukan.".into()))
}

async fn set_status(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<StatusBody>,
) -> Result<Json<Value>, ApiError> {
    require_seller(&s, &headers)?;
    let order = s.store.tx(|c| {
        let (mut order, _) = order_or_404(c, &id)?;
        domain::set_status(&mut order, &body.status)?;
        db::update_order(c, &order)?;
        Ok(order)
    })?;
    Ok(Json(public_order(&order)?))
}

async fn cancel_order(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let token = require_buyer(&headers)?;
    let order = s.store.tx(|c| {
        let (mut order, owner) = order_or_404(c, &id)?;
        if owner != token {
            return Err(ApiError::NotFound("Pesanan tidak ditemukan.".into()));
        }
        domain::buyer_cancel(&mut order)?;
        db::update_order(c, &order)?;
        Ok(order)
    })?;
    Ok(Json(public_order(&order)?))
}

async fn refund_done(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    require_seller(&s, &headers)?;
    let order = s.store.tx(|c| {
        let (mut order, _) = order_or_404(c, &id)?;
        domain::confirm_refund(&mut order)?;
        db::update_order(c, &order)?;
        Ok(order)
    })?;
    Ok(Json(public_order(&order)?))
}

async fn get_proof(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let seller = is_seller(&s, &headers)?;
    let token = buyer_token(&headers);
    let proof = s.store.with(|c| {
        let (order, owner) = order_or_404(c, &id)?;
        if !seller && token.as_deref() != Some(owner.as_str()) {
            return Err(ApiError::NotFound("Pesanan tidak ditemukan.".into()));
        }
        Ok(order.payment_proof)
    })?;
    if proof.is_empty() {
        return Err(ApiError::NotFound("Bukti transfer tidak tersedia.".into()));
    }
    Ok(Json(json!({ "paymentProof": proof })))
}

#[derive(Deserialize)]
struct ReviewBody {
    rating: u8,
    #[serde(default)]
    comment: String,
}

async fn add_review(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path((id, index)): Path<(String, usize)>,
    ApiJson(body): ApiJson<ReviewBody>,
) -> Result<Json<Value>, ApiError> {
    let token = require_buyer(&headers)?;
    let date_key = s.stamp().date_key;
    let (order, menu) = s.store.tx(|c| {
        let (mut order, owner) = order_or_404(c, &id)?;
        if owner != token {
            return Err(ApiError::NotFound("Pesanan tidak ditemukan.".into()));
        }
        let mut menus = db::load_menus(c)?;
        domain::add_review(
            &mut menus,
            &mut order,
            index,
            body.rating,
            &body.comment,
            new_id("rev"),
            &date_key,
        )?;
        let menu_id = order
            .items
            .get(index)
            .map(|i| i.menu_id.clone())
            .unwrap_or_default();
        let menu = menus
            .into_iter()
            .find(|m| m.id == menu_id)
            .ok_or_else(|| DomainError::NotFound("Menu tidak ditemukan.".into()))?;
        db::save_menu(c, &menu)?;
        db::update_order(c, &order)?;
        Ok((order, menu))
    })?;
    Ok(Json(
        json!({ "order": public_order(&order)?, "menu": menu }),
    ))
}

async fn create_menu(
    State(s): State<Shared>,
    headers: HeaderMap,
    ApiJson(input): ApiJson<MenuInput>,
) -> Result<(StatusCode, Json<Menu>), ApiError> {
    require_seller(&s, &headers)?;
    let v = domain::validate_menu(&input)?;
    let menu = Menu {
        id: new_id("menu"),
        name: v.name,
        category: v.category,
        price: v.price,
        image: v.image,
        in_stock: v.in_stock,
        reviews: vec![],
    };
    s.store.with(|c| db::save_menu(c, &menu))?;
    Ok((StatusCode::CREATED, Json(menu)))
}

async fn update_menu(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    ApiJson(input): ApiJson<MenuInput>,
) -> Result<Json<Menu>, ApiError> {
    require_seller(&s, &headers)?;
    let v = domain::validate_menu(&input)?;
    let menu = s.store.tx(|c| {
        let mut menu = db::load_menu(c, &id)?
            .ok_or_else(|| ApiError::NotFound("Menu tidak ditemukan.".into()))?;
        menu.name = v.name;
        menu.category = v.category;
        menu.price = v.price;
        menu.image = v.image;
        menu.in_stock = v.in_stock;
        db::save_menu(c, &menu)?;
        Ok(menu)
    })?;
    Ok(Json(menu))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StockBody {
    in_stock: bool,
}

async fn set_stock(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    ApiJson(body): ApiJson<StockBody>,
) -> Result<Json<Menu>, ApiError> {
    require_seller(&s, &headers)?;
    let menu = s.store.tx(|c| {
        let mut menu = db::load_menu(c, &id)?
            .ok_or_else(|| ApiError::NotFound("Menu tidak ditemukan.".into()))?;
        menu.in_stock = body.in_stock;
        db::save_menu(c, &menu)?;
        Ok(menu)
    })?;
    Ok(Json(menu))
}

async fn delete_menu(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    require_seller(&s, &headers)?;
    if s.store.with(|c| db::delete_menu(c, &id))? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound("Menu tidak ditemukan.".into()))
    }
}

#[derive(Deserialize)]
struct QrisBody {
    image: String,
}

async fn put_qris(
    State(s): State<Shared>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<QrisBody>,
) -> Result<Json<Value>, ApiError> {
    require_seller(&s, &headers)?;
    let image = domain::safe_image_url(&body.image)
        .filter(|u| u.to_ascii_lowercase().starts_with("data:image/"))
        .ok_or_else(|| ApiError::BadRequest("QRIS harus berupa gambar.".into()))?;
    s.store.with(|c| db::kv_set(c, "qris", &image))?;
    Ok(Json(json!({ "qris": image })))
}

async fn delete_qris(State(s): State<Shared>, headers: HeaderMap) -> Result<StatusCode, ApiError> {
    require_seller(&s, &headers)?;
    s.store.with(|c| db::kv_del(c, "qris"))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reset(State(s): State<Shared>, headers: HeaderMap) -> Result<StatusCode, ApiError> {
    require_seller(&s, &headers)?;
    s.store.tx(|c| {
        db::replace_menus(c, &domain::seed_menus())?;
        db::clear_orders(c)?;
        db::kv_del(c, "qris")
    })?;
    Ok(StatusCode::NO_CONTENT)
}

// ===== Kata sandi penjual =====

pub mod auth {
    use argon2::password_hash::{
        rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
    };
    use argon2::Argon2;

    pub fn hash(password: &str) -> Result<String, String> {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| e.to_string())
    }

    pub fn verify(stored: &str, password: &str) -> bool {
        PasswordHash::new(stored).is_ok_and(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
    }
}

/// Menyimpan akun penjual. Mengembalikan kata sandi yang dibuat otomatis bila belum ada.
pub fn ensure_seller(
    store: &Store,
    user: &str,
    password: Option<&str>,
) -> Result<Option<String>, ApiError> {
    let existing = store.with(|c| db::kv_get(c, "seller_hash"))?;
    let (plain, generated) = match (password, existing) {
        (Some(p), _) => (p.to_string(), None),
        (None, Some(_)) => return Ok(None),
        (None, None) => {
            let mut rng = rand::thread_rng();
            const ALPHA: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
            let p: String = (0..16)
                .map(|_| char::from(ALPHA[rng.gen_range(0..ALPHA.len())]))
                .collect();
            (p.clone(), Some(p))
        }
    };
    let hashed = auth::hash(&plain).map_err(|e| ApiError::Internal(format!("argon2: {e}")))?;
    store.with(|c| {
        db::kv_set(c, "seller_user", user)?;
        db::kv_set(c, "seller_hash", &hashed)
    })?;
    Ok(generated)
}
