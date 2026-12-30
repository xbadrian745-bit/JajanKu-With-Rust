//! Aturan bisnis JajanKu. Tanpa I/O: waktu dan id datang dari pemanggil.
//! Port setia dari logika JS di `jajanku-saklar-kaca.html`. Pengerasan yang
//! tidak ada di JS ditandai "pengerasan".

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::OnceLock;

pub const STEPS: [&str; 4] = [
    "Menunggu Konfirmasi",
    "Sedang Disiapkan",
    "Siap Diambil",
    "Selesai",
];
pub const CANCELLED: &str = "Dibatalkan";
pub const PICKUPS: [&str; 3] = [
    "Ambil Sekarang",
    "Jam Istirahat 1 (09:30)",
    "Jam Istirahat 2 (12:00)",
];
pub const CATEGORIES: [&str; 3] = ["Makanan Berat", "Minuman", "Cemilan"];
pub const MAX_QTY: u32 = 20;
pub const MIN_PRICE: i64 = 500;

pub const PAID: &str = "Lunas";
pub const PAY_AT_STALL: &str = "Bayar di Stan";
pub const REFUND_PENDING: &str = "Menunggu Pengembalian Dana";
pub const REFUNDED: &str = "Dana Dikembalikan";

const MAX_NAME: usize = 100;
const MAX_NOTE: usize = 200;
const MAX_COMMENT: usize = 1000;
const MAX_IMAGE: usize = 4_000_000;

pub const FALLBACK_IMAGE: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='600' height='400'%3E%3Crect width='600' height='400' fill='%23ffedd5'/%3E%3C/svg%3E";

#[derive(Debug, Clone, PartialEq)]
pub enum DomainError {
    Invalid(String),
    NotFound(String),
    Conflict(String),
    CartIssues(Vec<String>),
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(m) | Self::NotFound(m) | Self::Conflict(m) => f.write_str(m),
            Self::CartIssues(list) => f.write_str(&list.join(" ")),
        }
    }
}

impl std::error::Error for DomainError {}

type Result<T> = std::result::Result<T, DomainError>;

fn invalid<T>(msg: &str) -> Result<T> {
    Err(DomainError::Invalid(msg.to_string()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub author: String,
    pub rating: u8,
    pub comment: String,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Menu {
    pub id: String,
    pub name: String,
    pub category: String,
    pub price: i64,
    pub image: String,
    pub in_stock: bool,
    #[serde(default)]
    pub reviews: Vec<Review>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderItem {
    pub menu_id: String,
    pub name: String,
    pub price: i64,
    pub qty: u32,
    pub note: String,
    pub reviewed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: String,
    pub buyer_name: String,
    pub pickup_time: String,
    pub payment_method: String,
    pub payment_status: String,
    pub payment_proof: String,
    pub status: String,
    pub items: Vec<OrderItem>,
    pub total: i64,
    pub created_at: String,
    pub date_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancelled_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewItem {
    pub menu_id: String,
    pub price: i64,
    pub qty: u32,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewOrder {
    pub buyer_name: String,
    pub pickup_time: String,
    pub payment_method: String,
    #[serde(default)]
    pub payment_proof: String,
    pub items: Vec<NewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuInput {
    pub name: String,
    pub category: String,
    pub price: i64,
    #[serde(default)]
    pub image: String,
    pub in_stock: bool,
}

/// Waktu yang sudah diformat pemanggil: `time` "13.05", `date_key` "2026-12-30".
#[derive(Debug, Clone)]
pub struct Stamp {
    pub time: String,
    pub date_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub paid_total: i64,
    pub paid_count: usize,
    pub unpaid_total: i64,
    pub unpaid_count: usize,
    pub active: usize,
    pub waiting: usize,
    pub best: Option<BestSeller>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BestSeller {
    pub name: String,
    pub qty: u32,
}

// ===== Format =====

/// Setara `Number.toLocaleString('id-ID')`: titik sebagai pemisah ribuan.
pub fn rupiah(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    format!("Rp {}{}", if n < 0 { "-" } else { "" }, out)
}

/// Setara `toLocaleDateString('id-ID', {day:'numeric', month:'short', year:'numeric'})`.
pub fn date_label(key: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    let parts: Vec<&str> = key.split('-').collect();
    if let [y, m, d] = parts.as_slice() {
        if let (Ok(y), Ok(m), Ok(d)) = (y.parse::<i32>(), m.parse::<usize>(), d.parse::<u32>()) {
            if (1..=12).contains(&m) {
                return format!("{d} {} {y}", MONTHS[m - 1]);
            }
        }
    }
    "Tanggal tidak tercatat".to_string()
}

pub fn safe_image_url(value: &str) -> Option<String> {
    let url = value.trim();
    let lower = url.get(..11).unwrap_or(url).to_ascii_lowercase();
    let ok = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("data:image/");
    (ok && url.len() <= MAX_IMAGE).then(|| url.to_string())
}

// ===== Seed =====

pub fn seed_menus() -> Vec<Menu> {
    let photo =
        |id: &str| format!("https://images.unsplash.com/{id}?auto=format&fit=crop&w=600&q=80");
    let seed = |n: u8, name: &str, cat: &str, price: i64, img: &str, in_stock: bool| Menu {
        id: format!("menu-{n}"),
        name: name.into(),
        category: cat.into(),
        price,
        image: photo(img),
        in_stock,
        reviews: vec![],
    };
    vec![
        seed(
            1,
            "Nasi Goreng Spesial",
            "Makanan Berat",
            15000,
            "photo-1603133872878-684f208fb84b",
            true,
        ),
        seed(
            2,
            "Ayam Geprek Sambal Matah",
            "Makanan Berat",
            16000,
            "photo-1626082927389-6cd097cdc6ec",
            true,
        ),
        seed(
            3,
            "Mie Ayam Bakso",
            "Makanan Berat",
            14000,
            "photo-1569718212165-3a8278d5f624",
            true,
        ),
        seed(
            4,
            "Soto Ayam Lamongan",
            "Makanan Berat",
            13000,
            "photo-1547592166-23ac45744acd",
            true,
        ),
        seed(
            5,
            "Es Teh Manis",
            "Minuman",
            4000,
            "photo-1556679343-c7306c1976bc",
            true,
        ),
        seed(
            6,
            "Jus Alpukat Cokelat",
            "Minuman",
            10000,
            "photo-1623065422902-30a2d299bbe4",
            true,
        ),
        seed(
            7,
            "Risol Mayo",
            "Cemilan",
            3500,
            "photo-1601050690597-df0568f70950",
            true,
        ),
        seed(
            8,
            "Tahu Crispy Balado",
            "Cemilan",
            6000,
            "photo-1546069901-ba9599a7e63c",
            false,
        ),
    ]
}

// ===== Validasi =====

/// JS: `name.length >= 2` (satuan UTF-16) dan minimal 2 huruf `\p{L}`.
pub fn validate_buyer_name(raw: &str) -> Result<String> {
    static LETTER: OnceLock<Regex> = OnceLock::new();
    // INFALLIBLE: pola konstan `\p{L}` selalu valid.
    let letter = LETTER.get_or_init(|| Regex::new(r"\p{L}").expect("regex statis valid"));
    let name = raw.trim();
    if name.encode_utf16().count() < 2 || letter.find_iter(name).count() < 2 {
        return invalid("Masukkan nama pembeli yang jelas, minimal 2 huruf.");
    }
    if name.chars().count() > MAX_NAME {
        return invalid("Nama pembeli terlalu panjang.");
    }
    Ok(name.to_string())
}

pub fn validate_menu(input: &MenuInput) -> Result<MenuInput> {
    let name = input.name.trim();
    if name.is_empty() {
        return invalid("Nama menu wajib diisi.");
    }
    if name.chars().count() > MAX_NAME {
        return invalid("Nama menu terlalu panjang.");
    }
    if !CATEGORIES.contains(&input.category.as_str()) {
        return invalid("Kategori menu tidak dikenal.");
    }
    if input.price < MIN_PRICE {
        return invalid("Harga minimal Rp 500, tanpa desimal.");
    }
    let raw = input.image.trim();
    let image = if raw.is_empty() {
        FALLBACK_IMAGE.to_string()
    } else {
        match safe_image_url(raw) {
            Some(url) => url,
            None => {
                return invalid("Alamat gambar harus diawali http://, https://, atau data:image/.")
            }
        }
    };
    Ok(MenuInput {
        name: name.to_string(),
        category: input.category.clone(),
        price: input.price,
        image,
        in_stock: input.in_stock,
    })
}

// ===== Pesanan =====

/// Cek keranjang terhadap menu sekarang. Pesan sama dengan `checkCart` di JS.
pub fn check_cart(menus: &[Menu], items: &[NewItem]) -> Vec<String> {
    let mut issues = vec![];
    for item in items {
        let label = item.name.clone().unwrap_or_else(|| item.menu_id.clone());
        match menus.iter().find(|m| m.id == item.menu_id) {
            None => issues.push(format!(
                "{label} sudah dihapus penjual. Hapus dari keranjang."
            )),
            Some(m) if !m.in_stock => {
                issues.push(format!("{label} sudah habis. Hapus dari keranjang."))
            }
            Some(m) if m.price != item.price => issues.push(format!(
                "Harga {} berubah dari {} menjadi {}.",
                m.name,
                rupiah(item.price),
                rupiah(m.price)
            )),
            Some(_) => {}
        }
    }
    issues
}

pub fn build_order(menus: &[Menu], req: &NewOrder, seq: u64, stamp: &Stamp) -> Result<Order> {
    let buyer_name = validate_buyer_name(&req.buyer_name)?;
    if !PICKUPS.contains(&req.pickup_time.as_str()) {
        return invalid("Jam ambil tidak dikenal.");
    }
    let qris = match req.payment_method.as_str() {
        "QRIS" => true,
        "Tunai" => false,
        _ => return invalid("Metode pembayaran tidak dikenal."),
    };
    if req.items.is_empty() {
        return invalid("Keranjang masih kosong.");
    }
    if req.items.iter().any(|i| i.qty == 0 || i.qty > MAX_QTY) {
        return invalid("Jumlah per menu harus 1 sampai 20.");
    }
    let issues = check_cart(menus, &req.items);
    if !issues.is_empty() {
        return Err(DomainError::CartIssues(issues));
    }
    let payment_proof = if !qris || req.payment_proof.trim().is_empty() {
        String::new()
    } else {
        match safe_image_url(&req.payment_proof) {
            Some(url) if url.to_ascii_lowercase().starts_with("data:image/") => url,
            _ => return invalid("Bukti pembayaran harus berupa gambar."),
        }
    };

    let mut items = Vec::with_capacity(req.items.len());
    for line in &req.items {
        let menu = menus
            .iter()
            .find(|m| m.id == line.menu_id)
            .ok_or_else(|| DomainError::NotFound("Menu tidak ditemukan.".into()))?;
        let note = line.note.trim();
        if note.chars().count() > MAX_NOTE {
            return invalid("Catatan terlalu panjang.");
        }
        items.push(OrderItem {
            menu_id: menu.id.clone(),
            name: menu.name.clone(),
            price: menu.price,
            qty: line.qty,
            note: note.to_string(),
            reviewed: false,
        });
    }
    let total = items.iter().map(|i| i.price * i64::from(i.qty)).sum();

    Ok(Order {
        id: format!("CGO-{seq}"),
        buyer_name,
        pickup_time: req.pickup_time.clone(),
        payment_method: req.payment_method.clone(),
        payment_status: if qris { PAID } else { PAY_AT_STALL }.to_string(),
        payment_proof,
        status: if qris { STEPS[1] } else { STEPS[0] }.to_string(),
        items,
        total,
        created_at: stamp.time.clone(),
        date_key: stamp.date_key.clone(),
        cancelled_by: None,
    })
}

pub fn can_buyer_cancel(order: &Order) -> bool {
    order.status == STEPS[0] || (order.payment_method == "QRIS" && order.status == STEPS[1])
}

pub fn set_status(order: &mut Order, status: &str) -> Result<()> {
    if !STEPS.contains(&status) && status != CANCELLED {
        return invalid("Status pesanan tidak dikenal.");
    }
    // Pengerasan: UI menyatakan pesanan batal tidak bisa diaktifkan lagi.
    if order.status == CANCELLED {
        return Err(DomainError::Conflict(
            "Pesanan yang dibatalkan tidak bisa diaktifkan lagi.".into(),
        ));
    }
    order.status = status.to_string();
    if status == CANCELLED {
        order.cancelled_by = Some("Penjual".into());
        if order.payment_status == PAID {
            order.payment_status = REFUND_PENDING.into();
        }
    }
    if status == "Selesai" && order.payment_method == "Tunai" {
        order.payment_status = PAID.into();
    }
    Ok(())
}

pub fn buyer_cancel(order: &mut Order) -> Result<()> {
    if !can_buyer_cancel(order) {
        return Err(DomainError::Conflict(
            "Pesanan sudah diproses penjual, jadi tidak bisa dibatalkan.".into(),
        ));
    }
    order.status = CANCELLED.into();
    order.cancelled_by = Some("Pembeli".into());
    if order.payment_status == PAID {
        order.payment_status = REFUND_PENDING.into();
    }
    Ok(())
}

pub fn confirm_refund(order: &mut Order) -> Result<()> {
    if order.status != CANCELLED || order.payment_status != REFUND_PENDING {
        return Err(DomainError::Conflict(
            "Pesanan ini tidak menunggu pengembalian dana.".into(),
        ));
    }
    order.payment_status = REFUNDED.into();
    Ok(())
}

/// Menambah ulasan ke menu dan menandai item pesanan sudah diulas.
pub fn add_review(
    menus: &mut [Menu],
    order: &mut Order,
    index: usize,
    rating: u8,
    comment: &str,
    review_id: String,
    date_key: &str,
) -> Result<()> {
    // Pengerasan: JS hanya menyembunyikan form sampai pesanan Selesai.
    if order.status != "Selesai" {
        return Err(DomainError::Conflict(
            "Ulasan bisa dikirim setelah pesanan berstatus Selesai.".into(),
        ));
    }
    if !(1..=5).contains(&rating) {
        return invalid("Bintang harus 1 sampai 5.");
    }
    let comment = comment.trim();
    if comment.chars().count() > MAX_COMMENT {
        return invalid("Ulasan terlalu panjang.");
    }
    let author = order.buyer_name.clone();
    let item = order
        .items
        .get_mut(index)
        .ok_or_else(|| DomainError::NotFound("Item pesanan tidak ditemukan.".into()))?;
    if item.reviewed {
        return Err(DomainError::Conflict(
            "Ulasan untuk item ini sudah dikirim.".into(),
        ));
    }
    let menu = menus
        .iter_mut()
        .find(|m| m.id == item.menu_id)
        .ok_or_else(|| {
            DomainError::Conflict("Menu ini sudah dihapus, ulasan tidak bisa dikirim.".into())
        })?;
    menu.reviews.insert(
        0,
        Review {
            id: review_id,
            author,
            rating,
            comment: comment.to_string(),
            date: date_label(date_key),
        },
    );
    item.reviewed = true;
    Ok(())
}

// ===== Laporan =====

/// `orders` berurutan terbaru dulu, sama seperti state di JS.
pub fn report(orders: &[Order], today: &str) -> Report {
    let todays: Vec<&Order> = orders
        .iter()
        .filter(|o| o.date_key == today && o.status != CANCELLED)
        .collect();
    let (paid, unpaid): (Vec<&Order>, Vec<&Order>) =
        todays.iter().partition(|o| o.payment_status == PAID);

    let mut sold: Vec<(String, u32)> = vec![];
    for item in todays.iter().flat_map(|o| o.items.iter()) {
        match sold.iter_mut().find(|(n, _)| *n == item.name) {
            Some(entry) => entry.1 += item.qty,
            None => sold.push((item.name.clone(), item.qty)),
        }
    }
    // Urutan JS stabil: seri dimenangkan yang pertama masuk.
    let mut best: Option<&(String, u32)> = None;
    for entry in &sold {
        if best.is_none_or(|b| entry.1 > b.1) {
            best = Some(entry);
        }
    }

    Report {
        paid_total: paid.iter().map(|o| o.total).sum(),
        paid_count: paid.len(),
        unpaid_total: unpaid.iter().map(|o| o.total).sum(),
        unpaid_count: unpaid.len(),
        active: orders
            .iter()
            .filter(|o| STEPS.contains(&o.status.as_str()) && o.status != "Selesai")
            .count(),
        waiting: orders.iter().filter(|o| o.status == STEPS[0]).count(),
        best: best.map(|(name, qty)| BestSeller {
            name: name.clone(),
            qty: *qty,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp() -> Stamp {
        Stamp {
            time: "13.05".into(),
            date_key: "2026-12-30".into(),
        }
    }

    fn cash(menu: &str, qty: u32) -> NewOrder {
        let price = seed_menus()
            .iter()
            .find(|m| m.id == menu)
            .map_or(0, |m| m.price);
        NewOrder {
            buyer_name: " Budi ".into(),
            pickup_time: PICKUPS[1].into(),
            payment_method: "Tunai".into(),
            payment_proof: String::new(),
            items: vec![NewItem {
                menu_id: menu.into(),
                price,
                qty,
                note: " pedas ".into(),
                name: None,
            }],
        }
    }

    #[test]
    fn formats_like_id_id() {
        assert_eq!(rupiah(15000), "Rp 15.000");
        assert_eq!(rupiah(1234567), "Rp 1.234.567");
        assert_eq!(rupiah(0), "Rp 0");
        assert_eq!(date_label("2026-12-30"), "30 Des 2026");
        assert_eq!(date_label("2026-05-01"), "1 Mei 2026");
        assert_eq!(date_label(""), "Tanggal tidak tercatat");
    }

    #[test]
    fn buyer_name_needs_two_letters() {
        assert!(validate_buyer_name("A").is_err());
        assert!(validate_buyer_name("12").is_err());
        assert!(validate_buyer_name("  ").is_err());
        assert_eq!(validate_buyer_name(" Bu ").unwrap(), "Bu");
    }

    #[test]
    fn cash_order_waits_for_seller() {
        let o = build_order(&seed_menus(), &cash("menu-1", 2), 1, &stamp()).unwrap();
        assert_eq!(
            (o.id.as_str(), o.status.as_str(), o.payment_status.as_str()),
            ("CGO-1", "Menunggu Konfirmasi", "Bayar di Stan")
        );
        assert_eq!(o.total, 30000);
        assert_eq!(o.items[0].note, "pedas");
    }

    #[test]
    fn out_of_stock_and_price_change_block_checkout() {
        let menus = seed_menus();
        let mut req = cash("menu-8", 1);
        assert!(
            matches!(build_order(&menus, &req, 1, &stamp()), Err(DomainError::CartIssues(i)) if i[0].contains("sudah habis"))
        );
        req = cash("menu-1", 1);
        req.items[0].price = 14000;
        let err = build_order(&menus, &req, 1, &stamp()).unwrap_err();
        assert_eq!(
            err,
            DomainError::CartIssues(vec![
                "Harga Nasi Goreng Spesial berubah dari Rp 14.000 menjadi Rp 15.000.".into()
            ])
        );
        req.items[0].menu_id = "menu-x".into();
        assert!(
            matches!(build_order(&menus, &req, 1, &stamp()), Err(DomainError::CartIssues(i)) if i[0].contains("sudah dihapus"))
        );
    }

    #[test]
    fn qty_bounds() {
        assert!(build_order(&seed_menus(), &cash("menu-1", 0), 1, &stamp()).is_err());
        assert!(build_order(&seed_menus(), &cash("menu-1", 21), 1, &stamp()).is_err());
        assert!(build_order(&seed_menus(), &cash("menu-1", 20), 1, &stamp()).is_ok());
    }

    #[test]
    fn cash_finish_marks_paid_and_qris_cancel_needs_refund() {
        let menus = seed_menus();
        let mut o = build_order(&menus, &cash("menu-1", 1), 1, &stamp()).unwrap();
        set_status(&mut o, "Selesai").unwrap();
        assert_eq!(o.payment_status, "Lunas");

        let mut req = cash("menu-5", 1);
        req.payment_method = "QRIS".into();
        let mut q = build_order(&menus, &req, 2, &stamp()).unwrap();
        assert_eq!(
            (q.status.as_str(), q.payment_status.as_str()),
            ("Sedang Disiapkan", "Lunas")
        );
        assert!(can_buyer_cancel(&q));
        buyer_cancel(&mut q).unwrap();
        assert_eq!(
            (q.cancelled_by.as_deref(), q.payment_status.as_str()),
            (Some("Pembeli"), "Menunggu Pengembalian Dana")
        );
        confirm_refund(&mut q).unwrap();
        assert_eq!(q.payment_status, "Dana Dikembalikan");
        assert!(confirm_refund(&mut q).is_err());
        assert!(set_status(&mut q, "Selesai").is_err());
    }

    #[test]
    fn buyer_cannot_cancel_after_seller_accepts_cash() {
        let mut o = build_order(&seed_menus(), &cash("menu-1", 1), 1, &stamp()).unwrap();
        set_status(&mut o, "Sedang Disiapkan").unwrap();
        assert!(!can_buyer_cancel(&o));
        assert!(buyer_cancel(&mut o).is_err());
    }

    #[test]
    fn review_once_after_done() {
        let mut menus = seed_menus();
        let mut o = build_order(&menus, &cash("menu-1", 1), 1, &stamp()).unwrap();
        assert!(add_review(
            &mut menus,
            &mut o,
            0,
            5,
            "enak",
            "rev-1".into(),
            "2026-12-30"
        )
        .is_err());
        set_status(&mut o, "Selesai").unwrap();
        add_review(
            &mut menus,
            &mut o,
            0,
            5,
            " enak ",
            "rev-1".into(),
            "2026-12-30",
        )
        .unwrap();
        assert!(o.items[0].reviewed);
        assert_eq!(
            (
                menus[0].reviews[0].comment.as_str(),
                menus[0].reviews[0].date.as_str()
            ),
            ("enak", "30 Des 2026")
        );
        assert!(add_review(&mut menus, &mut o, 0, 5, "", "rev-2".into(), "2026-12-30").is_err());
    }

    #[test]
    fn menu_validation_matches_form_rules() {
        let ok = MenuInput {
            name: " Bakso ".into(),
            category: "Makanan Berat".into(),
            price: 500,
            image: String::new(),
            in_stock: true,
        };
        let v = validate_menu(&ok).unwrap();
        assert_eq!(
            (v.name.as_str(), v.image.as_str()),
            ("Bakso", FALLBACK_IMAGE)
        );
        assert!(validate_menu(&MenuInput {
            price: 499,
            ..ok.clone()
        })
        .is_err());
        assert!(validate_menu(&MenuInput {
            name: "  ".into(),
            ..ok.clone()
        })
        .is_err());
        assert!(validate_menu(&MenuInput {
            image: "javascript:alert(1)".into(),
            ..ok.clone()
        })
        .is_err());
        assert!(validate_menu(&MenuInput {
            image: "HTTPS://x.id/a.png".into(),
            ..ok
        })
        .is_ok());
    }

    #[test]
    fn report_counts_today_and_picks_first_best_on_tie() {
        let menus = seed_menus();
        let a = build_order(&menus, &cash("menu-1", 2), 1, &stamp()).unwrap();
        let mut b = build_order(&menus, &cash("menu-5", 2), 2, &stamp()).unwrap();
        set_status(&mut b, "Selesai").unwrap();
        let mut old = build_order(&menus, &cash("menu-3", 9), 3, &stamp()).unwrap();
        old.date_key = "2026-12-29".into();
        let orders = vec![old, b, a];
        let r = report(&orders, "2026-12-30");
        assert_eq!(
            (r.paid_total, r.paid_count, r.unpaid_total, r.unpaid_count),
            (8000, 1, 30000, 1)
        );
        assert_eq!((r.active, r.waiting), (2, 2));
        assert_eq!(
            r.best,
            Some(BestSeller {
                name: "Es Teh Manis".into(),
                qty: 2
            })
        );
    }
}
