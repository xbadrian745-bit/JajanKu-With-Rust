use base64::{engine::general_purpose::STANDARD, Engine};
use gloo_net::http::Request;
use jajanku_domain::{
    self as domain, Menu, MenuInput, NewItem, NewOrder, Order, CATEGORIES, PICKUPS, STEPS,
};
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};

mod views;
use views::*;
mod modals;
use modals::*;

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    menus: Vec<Menu>,
    orders: Vec<Order>,
    qris: Option<String>,
    seller_authed: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct CartLine {
    menu_id: String,
    name: String,
    price: i64,
    qty: u32,
    note: String,
}

#[derive(Clone, Default)]
struct MenuDraft {
    id: Option<String>,
    name: String,
    category: String,
    price: String,
    image: String,
    in_stock: bool,
}

fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

fn storage_set(key: &str, value: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(key, value);
    }
}

fn buyer_id() -> String {
    const KEY: &str = "jajanku_buyer_token_v1";
    if let Some(id) = storage_get(KEY).filter(|s| {
        (16..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return id;
    }
    let mut bytes = [0u8; 16];
    web_sys::window()
        .unwrap()
        .crypto()
        .unwrap()
        .get_random_values_with_u8_array(&mut bytes)
        .unwrap();
    let id = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    storage_set(KEY, &id);
    id
}

async fn api(method: &str, path: &str, body: Value) -> Result<Value, String> {
    let url = format!("/api{path}");
    let builder = match method {
        "GET" => Request::get(&url),
        "POST" => Request::post(&url),
        "PUT" => Request::put(&url),
        "PATCH" => Request::patch(&url),
        "DELETE" => Request::delete(&url),
        _ => return Err("Metode tidak dikenal.".into()),
    }
    .header("X-Buyer-Token", &buyer_id());
    let response = if method == "GET" || method == "DELETE" {
        builder.send().await
    } else {
        builder
            .header("Content-Type", "application/json")
            .body(body.to_string())
            .map_err(|e| e.to_string())?
            .send()
            .await
    }
    .map_err(|_| "Server tidak bisa dihubungi.".to_string())?;
    let status = response.status();
    let text = response.text().await.map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        return Err(value["error"]
            .as_str()
            .unwrap_or("Permintaan gagal.")
            .to_string());
    }
    Ok(value)
}

#[derive(Clone, Copy)]
struct Ui {
    data: RwSignal<Snapshot>,
    cart: RwSignal<Vec<CartLine>>,
    seller: RwSignal<bool>,
    tab: RwSignal<String>,
    modal: RwSignal<String>,
    query: RwSignal<String>,
    category: RwSignal<String>,
    sort: RwSignal<String>,
    filter: RwSignal<String>,
    name: RwSignal<String>,
    pickup: RwSignal<String>,
    payment: RwSignal<String>,
    proof: RwSignal<String>,
    user: RwSignal<String>,
    password: RwSignal<String>,
    draft: RwSignal<MenuDraft>,
    selected: RwSignal<String>,
    review_index: RwSignal<usize>,
    rating: RwSignal<u8>,
    comment: RwSignal<String>,
    image: RwSignal<String>,
    report: RwSignal<Value>,
    message: RwSignal<String>,
    busy: RwSignal<bool>,
}

impl Ui {
    fn notice(self, message: impl Into<String>) {
        self.message.set(message.into());
    }

    fn save_cart(self) {
        if let Ok(text) = serde_json::to_string(&self.cart.get_untracked()) {
            storage_set("jajanku_web_cart_v1", &text);
        }
    }

    async fn refresh(self) -> Result<(), String> {
        let mut value = api("GET", "/state", Value::Null).await?;
        if let Some(orders) = value["orders"].as_array_mut() {
            for order in orders {
                if order["hasProof"].as_bool() == Some(true) {
                    order["paymentProof"] = json!("available");
                }
            }
        }
        let next: Snapshot = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if self.data.get_untracked() != next {
            self.data.set(next.clone());
        }
        if !next.seller_authed && self.seller.get_untracked() {
            self.seller.set(false);
            self.tab.set("catalog".into());
        }
        Ok(())
    }

    fn perform(self, method: &'static str, path: String, body: Value, action: &'static str) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        spawn_local(async move {
            let result = api(method, &path, body).await;
            match result {
                Ok(value) => {
                    match action {
                        "checkout" => {
                            self.cart.set(vec![]);
                            self.save_cart();
                            self.proof.set(String::new());
                            self.selected
                                .set(value["id"].as_str().unwrap_or_default().into());
                            self.modal.set("receipt".into());
                            self.notice("Pesanan berhasil dibuat.");
                        }
                        "login" => {
                            self.password.set(String::new());
                            self.seller.set(true);
                            self.tab.set("orders".into());
                            self.modal.set(String::new());
                            self.notice("Berhasil masuk sebagai penjual.");
                        }
                        "logout" => {
                            self.seller.set(false);
                            self.tab.set("catalog".into());
                            self.modal.set(String::new());
                            self.notice("Anda sudah keluar.");
                        }
                        _ => {
                            self.modal.set(String::new());
                            self.notice(action);
                        }
                    }
                    if let Err(e) = self.refresh().await {
                        self.notice(e);
                    }
                }
                Err(e) => self.notice(e),
            }
            self.busy.set(false);
        });
    }

    fn add(self, menu: &Menu) {
        if !menu.in_stock {
            return;
        }
        let mut limit = false;
        self.cart.update(|cart| {
            if let Some(line) = cart.iter_mut().find(|c| c.menu_id == menu.id) {
                if line.qty >= domain::MAX_QTY {
                    limit = true;
                } else {
                    line.qty += 1;
                }
            } else {
                cart.push(CartLine {
                    menu_id: menu.id.clone(),
                    name: menu.name.clone(),
                    price: menu.price,
                    qty: 1,
                    note: String::new(),
                });
            }
        });
        self.save_cart();
        self.notice(if limit {
            "Jumlah maksimal 20 per menu."
        } else {
            "Ditambahkan ke keranjang."
        });
    }

    fn checkout(self) {
        let name = match domain::validate_buyer_name(&self.name.get_untracked()) {
            Ok(n) => n,
            Err(e) => {
                self.notice(e.to_string());
                return;
            }
        };
        let cart = self.cart.get_untracked();
        if cart.is_empty() {
            self.notice("Keranjang masih kosong.");
            return;
        }
        if self.payment.get_untracked() == "QRIS" && self.proof.get_untracked().is_empty() {
            self.notice("Unggah bukti pembayaran QRIS terlebih dahulu.");
            return;
        }
        let order = NewOrder {
            buyer_name: name,
            pickup_time: self.pickup.get_untracked(),
            payment_method: self.payment.get_untracked(),
            payment_proof: self.proof.get_untracked(),
            items: cart
                .into_iter()
                .map(|c| NewItem {
                    menu_id: c.menu_id,
                    name: Some(c.name),
                    price: c.price,
                    qty: c.qty,
                    note: c.note,
                })
                .collect(),
        };
        self.perform("POST", "/orders".into(), json!(order), "checkout");
    }

    fn open_menu(self, menu: Option<Menu>) {
        let draft = match menu {
            Some(m) => MenuDraft {
                id: Some(m.id),
                name: m.name,
                category: m.category,
                price: m.price.to_string(),
                image: m.image,
                in_stock: m.in_stock,
            },
            None => MenuDraft {
                category: CATEGORIES[0].into(),
                in_stock: true,
                ..Default::default()
            },
        };
        self.draft.set(draft);
        self.modal.set("menu".into());
    }

    fn save_menu(self) {
        let d = self.draft.get_untracked();
        let price = match d.price.parse::<i64>() {
            Ok(p) => p,
            Err(_) => {
                self.notice("Harga harus berupa angka.");
                return;
            }
        };
        let input = MenuInput {
            name: d.name,
            category: d.category,
            price,
            image: d.image,
            in_stock: d.in_stock,
        };
        if let Err(e) = domain::validate_menu(&input) {
            self.notice(e.to_string());
            return;
        }
        let (method, path) = match d.id {
            Some(id) => ("PUT", format!("/menus/{id}")),
            None => ("POST", "/menus".into()),
        };
        self.perform(method, path, json!(input), "Menu disimpan.");
    }

    fn load_report(self) {
        self.tab.set("report".into());
        spawn_local(async move {
            match api("GET", "/report", Value::Null).await {
                Ok(v) => self.report.set(v),
                Err(e) => self.notice(e),
            }
        });
    }
}

async fn read_image(file: web_sys::File) -> Result<String, String> {
    if !file.type_().starts_with("image/") || file.size() > 2_800_000.0 {
        return Err("Pilih gambar dengan ukuran maksimal 2,8 MB.".into());
    }
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "Gambar gagal dibaca.")?;
    let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
    Ok(format!(
        "data:{};base64,{}",
        file.type_(),
        STANDARD.encode(bytes)
    ))
}

fn image_input(ev: web_sys::Event, ui: Ui, target: &'static str) {
    let Some(input) = ev
        .target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    let Some(file) = input.files().and_then(|f| f.get(0)) else {
        return;
    };
    spawn_local(async move {
        match read_image(file).await {
            Ok(data) => match target {
                "menu" => ui.draft.update(|d| d.image = data),
                "proof" => ui.proof.set(data),
                "qris" => ui.image.set(data),
                _ => {}
            },
            Err(e) => ui.notice(e),
        }
    });
}

#[component]
fn App() -> impl IntoView {
    let cart = storage_get("jajanku_web_cart_v1")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let ui = Ui {
        data: RwSignal::new(Snapshot::default()),
        cart: RwSignal::new(cart),
        seller: RwSignal::new(false),
        tab: RwSignal::new("catalog".into()),
        modal: RwSignal::new(String::new()),
        query: RwSignal::new(String::new()),
        category: RwSignal::new("Semua".into()),
        sort: RwSignal::new("default".into()),
        filter: RwSignal::new("Semua".into()),
        name: RwSignal::new(String::new()),
        pickup: RwSignal::new(PICKUPS[1].into()),
        payment: RwSignal::new("Tunai".into()),
        proof: RwSignal::new(String::new()),
        user: RwSignal::new(String::new()),
        password: RwSignal::new(String::new()),
        draft: RwSignal::new(MenuDraft::default()),
        selected: RwSignal::new(String::new()),
        review_index: RwSignal::new(0),
        rating: RwSignal::new(5),
        comment: RwSignal::new(String::new()),
        image: RwSignal::new(String::new()),
        report: RwSignal::new(Value::Null),
        message: RwSignal::new(String::new()),
        busy: RwSignal::new(false),
    };
    spawn_local(async move {
        if let Err(e) = ui.refresh().await {
            ui.notice(e);
        }
    });
    let timer = gloo_timers::callback::Interval::new(10000, move || {
        if !ui.busy.get_untracked() {
            spawn_local(async move {
                let _ = ui.refresh().await;
            });
        }
    });
    let timer = send_wrapper::SendWrapper::new(timer);
    on_cleanup(move || drop(timer));
    view! {
        <header class="topbar">
            <button class="brand" on:click=move |_| {
                ui.seller.set(false); ui.tab.set("catalog".into()); ui.modal.set(String::new());
            }><span class="brand-icon">"♨"</span><span>"Jajan"<b>"Ku"</b></span></button>
            <input class="search" placeholder="Cari menu atau nama pembeli" aria-label="Cari"
                prop:value=move || ui.query.get()
                on:input=move |e| ui.query.set(event_target_value(&e)) />
            <div class="switch">
                <button class:active=move || !ui.seller.get() on:click=move |_| {
                    ui.seller.set(false); ui.tab.set("catalog".into());
                }>"Pembeli"</button>
                <button class:active=move || ui.seller.get() on:click=move |_| {
                    if ui.data.get_untracked().seller_authed {
                        ui.seller.set(true); ui.tab.set("orders".into());
                    } else { ui.modal.set("login".into()); }
                }>"Penjual"</button>
            </div>
            {move || if ui.seller.get() {
                view! { <button class="primary" on:click=move |_| ui.perform(
                    "POST", "/logout".into(), Value::Null, "logout")>"Keluar"</button> }.into_any()
            } else {
                view! { <button class="primary" on:click=move |_| ui.modal.set("cart".into())>
                    "Keranjang " <span class="count">{move || ui.cart.get().iter().map(|c| c.qty).sum::<u32>()}</span>
                </button> }.into_any()
            }}
        </header>
        <main>
            <section class="intro">
                <div><h1>{move || if ui.seller.get() { "Dasbor Penjual" } else { "Pesan dulu, ambil saat istirahat" }}</h1>
                <p class="muted">"Istirahat 1 pukul 09.30 · Istirahat 2 pukul 12.00"</p></div>
                <nav class="tabs">
                    {move || if ui.seller.get() {
                        view! { <div class="tabs">
                            <button class:active=move || ui.tab.get() == "orders" on:click=move |_| ui.tab.set("orders".into())>"Pesanan"</button>
                            <button class:active=move || ui.tab.get() == "menus" on:click=move |_| ui.tab.set("menus".into())>"Menu"</button>
                            <button class:active=move || ui.tab.get() == "report" on:click=move |_| ui.load_report()>"Laporan"</button>
                        </div> }.into_any()
                    } else {
                        view! { <div class="tabs">
                            <button class:active=move || ui.tab.get() == "catalog" on:click=move |_| ui.tab.set("catalog".into())>"Katalog Menu"</button>
                            <button class:active=move || ui.tab.get() == "orders" on:click=move |_| ui.tab.set("orders".into())>
                                "Pesanan Saya " <span class="count">{move || ui.data.get().orders.len()}</span>
                            </button>
                        </div> }.into_any()
                    }}
                </nav>
            </section>
            {move || {
                let seller = ui.seller.get();
                match (seller, ui.tab.get().as_str()) {
                    (false, "catalog") => view! { <Catalog ui/> }.into_any(),
                    (_, "orders") => view! { <Orders ui/> }.into_any(),
                    (true, "menus") => view! { <SellerMenus ui/> }.into_any(),
                    (true, "report") => view! { <ReportView ui/> }.into_any(),
                    _ => view! { <Catalog ui/> }.into_any(),
                }
            }}
        </main>
        <ModalHost ui/>
        {move || {
            let msg = ui.message.get();
            if msg.is_empty() { None } else {
                Some(view! { <div class="toast" role="status">{msg}
                    <button on:click=move |_| ui.message.set(String::new()) aria-label="Tutup">"×"</button></div> })
            }
        }}
    }
}

fn main() {
    leptos::mount::mount_to_body(App);
}
