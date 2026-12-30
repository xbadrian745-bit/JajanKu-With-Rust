use super::*;

fn confirm(message: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.confirm_with_message(message).ok())
        .unwrap_or(false)
}

#[component]
pub(super) fn SellerMenus(ui: Ui) -> impl IntoView {
    view! {
        <section>
            <div class="toolbar">
                <h2>"Kelola Menu"</h2>
                <div class="actions">
                    <button on:click=move |_| {
                        ui.image.set(ui.data.get_untracked().qris.unwrap_or_default());
                        ui.modal.set("qris".into());
                    }>"Atur QRIS"</button>
                    <button class="danger" on:click=move |_| {
                        if confirm("Reset pesanan, menu, dan QRIS ke kondisi awal?") {
                            ui.perform("POST", "/reset".into(), Value::Null, "Data direset.");
                        }
                    }>"Reset data"</button>
                    <button class="primary" on:click=move |_| ui.open_menu(None)>"Tambah menu"</button>
                </div>
            </div>
            <div class="menu-grid">
                {move || ui.data.get().menus.into_iter().map(|m| {
                    let edit = m.clone();
                    let stock_id = m.id.clone();
                    let delete_id = m.id.clone();
                    view! {
                        <article class="menu-card">
                            <div class="photo"><img src=m.image alt=m.name.clone()/>
                                <span class="badge">{if m.in_stock { "Tersedia" } else { "Habis" }}</span></div>
                            <div class="card-body">
                                <small>{m.category}</small><h3>{m.name}</h3><strong>{domain::rupiah(m.price)}</strong>
                                <div class="actions">
                                    <button on:click=move |_| ui.open_menu(Some(edit.clone()))>"Edit"</button>
                                    <button on:click=move |_| ui.perform("PATCH", format!("/menus/{stock_id}/stock"),
                                        json!({"inStock": !m.in_stock}), "Stok diperbarui.")>
                                        {if m.in_stock { "Tandai habis" } else { "Tersedia" }}
                                    </button>
                                    <button class="danger" on:click=move |_| {
                                        if confirm("Hapus menu ini?") {
                                            ui.perform("DELETE", format!("/menus/{delete_id}"), Value::Null, "Menu dihapus.");
                                        }
                                    }>"Hapus"</button>
                                </div>
                            </div>
                        </article>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}

#[component]
pub(super) fn ReportView(ui: Ui) -> impl IntoView {
    view! {
        <section class="panel">
            <div class="toolbar"><h2>"Laporan Hari Ini"</h2>
                <button on:click=move |_| ui.load_report()>"Perbarui"</button></div>
            <div class="report-grid">
                {move || {
                    let r = ui.report.get();
                    let paid = r["paidTotal"].as_i64().unwrap_or(0);
                    let unpaid = r["unpaidTotal"].as_i64().unwrap_or(0);
                    let best = r["best"]["name"].as_str().unwrap_or("Belum ada").to_string();
                    [
                        ("Pendapatan lunas", domain::rupiah(paid)),
                        ("Belum dibayar", domain::rupiah(unpaid)),
                        ("Pesanan aktif", r["active"].as_u64().unwrap_or(0).to_string()),
                        ("Menunggu konfirmasi", r["waiting"].as_u64().unwrap_or(0).to_string()),
                        ("Menu terlaris", best),
                    ].into_iter().map(|(label, value)| view! {
                        <div class="stat"><small>{label}</small><strong>{value}</strong></div>
                    }).collect_view()
                }}
            </div>
        </section>
    }
}

#[component]
pub(super) fn ModalHost(ui: Ui) -> impl IntoView {
    move || {
        let modal = ui.modal.get();
        if modal.is_empty() {
            return None;
        }
        Some(view! {
            <div class="overlay" on:click=move |_| ui.modal.set(String::new())>
                <section class="dialog" role="dialog" aria-modal="true"
                    on:click=move |e| e.stop_propagation()>
                    <button class="close" aria-label="Tutup" on:click=move |_| ui.modal.set(String::new())>"×"</button>
                    {match modal.as_str() {
                        "login" => view! { <LoginForm ui/> }.into_any(),
                        "cart" => view! { <CartForm ui/> }.into_any(),
                        "menu" => view! { <MenuForm ui/> }.into_any(),
                        "qris" => view! { <QrisForm ui/> }.into_any(),
                        "receipt" => view! { <Receipt ui/> }.into_any(),
                        "review" => view! { <ReviewForm ui/> }.into_any(),
                        "reviews" => view! { <Reviews ui/> }.into_any(),
                        "proof" => view! { <div><h2>"Bukti QRIS"</h2><img class="preview" src=move || ui.image.get()/></div> }.into_any(),
                        _ => view! { <div></div> }.into_any(),
                    }}
                </section>
            </div>
        })
    }
}

#[component]
fn LoginForm(ui: Ui) -> impl IntoView {
    view! {
        <form on:submit=move |e| {
            e.prevent_default();
            ui.perform("POST", "/login".into(), json!({"user": ui.user.get_untracked(),
                "password": ui.password.get_untracked()}), "login");
        }>
            <h2>"Login Penjual"</h2><p class="muted">"Masukkan akun penjual untuk membuka dasbor."</p>
            <label>"Nama pengguna"
                <input required autocomplete="username" prop:value=move || ui.user.get()
                    on:input=move |e| ui.user.set(event_target_value(&e))/>
            </label>
            <label>"Kata sandi"
                <input required type="password" autocomplete="current-password" prop:value=move || ui.password.get()
                    on:input=move |e| ui.password.set(event_target_value(&e))/>
            </label>
            <button class="primary" type="submit" disabled=move || ui.busy.get()>"Masuk"</button>
        </form>
    }
}

#[component]
fn CartForm(ui: Ui) -> impl IntoView {
    view! {
        <form on:submit=move |e| { e.prevent_default(); ui.checkout(); }>
            <h2>"Keranjang"</h2>
            {move || {
                let cart = ui.cart.get();
                if cart.is_empty() { return view! { <p class="empty">"Keranjang masih kosong."</p> }.into_any(); }
                cart.into_iter().map(|line| {
                    let minus = line.menu_id.clone();
                    let plus = line.menu_id.clone();
                    let remove = line.menu_id.clone();
                    let note = line.menu_id.clone();
                    view! {
                        <div class="cart-line">
                            <div class="line"><strong>{line.name}</strong><strong>{domain::rupiah(line.price * line.qty as i64)}</strong></div>
                            <div class="actions">
                                <button type="button" on:click=move |_| {
                                    ui.cart.update(|c| {
                                        if let Some(l) = c.iter_mut().find(|l| l.menu_id == minus) { l.qty = l.qty.saturating_sub(1); }
                                        c.retain(|l| l.qty > 0);
                                    }); ui.save_cart();
                                }>"−"</button>
                                <span>{line.qty}</span>
                                <button type="button" on:click=move |_| {
                                    ui.cart.update(|c| { if let Some(l) = c.iter_mut().find(|l| l.menu_id == plus) {
                                        l.qty = (l.qty + 1).min(domain::MAX_QTY);
                                    }}); ui.save_cart();
                                }> "+"</button>
                                <button type="button" class="danger" on:click=move |_| {
                                    ui.cart.update(|c| c.retain(|l| l.menu_id != remove)); ui.save_cart();
                                }>"Hapus"</button>
                            </div>
                            <input placeholder="Catatan (opsional)" maxlength="200" prop:value=line.note
                                on:change=move |e| {
                                    let value = event_target_value(&e);
                                    ui.cart.update(|c| { if let Some(l) = c.iter_mut().find(|l| l.menu_id == note) { l.note = value; }});
                                    ui.save_cart();
                                }/>
                        </div>
                    }
                }).collect_view().into_any()
            }}
            <div class="line total"><strong>"Total"</strong><strong>{move ||
                domain::rupiah(ui.cart.get().iter().map(|c| c.price * c.qty as i64).sum())}</strong></div>
            <label>"Nama pembeli *"
                <input required maxlength="100" placeholder="Masukkan nama pembeli" prop:value=move || ui.name.get()
                    on:input=move |e| ui.name.set(event_target_value(&e))/>
            </label>
            <label>"Waktu pengambilan"
                <select prop:value=move || ui.pickup.get() on:change=move |e| ui.pickup.set(event_target_value(&e))>
                    {PICKUPS.into_iter().map(|s| view! { <option value=s>{s}</option> }).collect_view()}
                </select>
            </label>
            <label>"Pembayaran"
                <select prop:value=move || ui.payment.get() on:change=move |e| ui.payment.set(event_target_value(&e))>
                    <option value="Tunai">"Tunai"</option><option value="QRIS">"QRIS"</option>
                </select>
            </label>
            {move || if ui.payment.get() == "QRIS" {
                Some(view! {
                    {move || ui.data.get().qris.map(|src| view! { <img class="preview" src=src alt="QRIS"/> })}
                    <label>"Bukti pembayaran"
                        <input type="file" accept="image/*" on:change=move |e| image_input(e, ui, "proof")/>
                    </label>
                    {move || { let src = ui.proof.get(); if src.is_empty() { None } else { Some(view! { <img class="preview" src=src alt="Bukti"/> }) } }}
                })
            } else { None }}
            <button class="primary" type="submit" disabled=move || ui.busy.get() || ui.cart.get().is_empty()>"Pesan sekarang"</button>
        </form>
    }
}

#[component]
fn MenuForm(ui: Ui) -> impl IntoView {
    view! {
        <form on:submit=move |e| { e.prevent_default(); ui.save_menu(); }>
            <h2>{if ui.draft.get_untracked().id.is_some() { "Edit menu" } else { "Tambah menu" }}</h2>
            <label>"Nama menu"
                <input required maxlength="100" prop:value=move || ui.draft.get().name
                    on:input=move |e| ui.draft.update(|d| d.name = event_target_value(&e))/>
            </label>
            <label>"Kategori"
                <select prop:value=move || ui.draft.get().category
                    on:change=move |e| ui.draft.update(|d| d.category = event_target_value(&e))>
                    {CATEGORIES.into_iter().map(|s| view! { <option value=s>{s}</option> }).collect_view()}
                </select>
            </label>
            <label>"Harga (Rp)"
                <input required type="number" min="500" step="1" prop:value=move || ui.draft.get().price
                    on:input=move |e| ui.draft.update(|d| d.price = event_target_value(&e))/>
            </label>
            <label>"Alamat gambar"
                <input placeholder="https://..." prop:value=move || {
                    let image = ui.draft.get().image;
                    if image.starts_with("data:") { String::new() } else { image }
                } on:change=move |e| ui.draft.update(|d| d.image = event_target_value(&e))/>
            </label>
            <label>"Atau unggah gambar"
                <input type="file" accept="image/*" on:change=move |e| image_input(e, ui, "menu")/>
            </label>
            {move || {
                let src = ui.draft.get().image;
                if src.is_empty() { None } else { Some(view! { <img class="preview" src=src alt="Pratinjau menu"/> }) }
            }}
            <label class="check">
                <input type="checkbox" prop:checked=move || ui.draft.get().in_stock on:change=move |e| {
                    let checked = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                        .is_some_and(|i| i.checked());
                    ui.draft.update(|d| d.in_stock = checked);
                }/>"Tersedia"
            </label>
            <button class="primary" type="submit" disabled=move || ui.busy.get()>"Simpan menu"</button>
        </form>
    }
}

#[component]
fn QrisForm(ui: Ui) -> impl IntoView {
    view! {
        <form on:submit=move |e| {
            e.prevent_default();
            let image = ui.image.get_untracked();
            if image.is_empty() { ui.notice("Pilih gambar QRIS terlebih dahulu."); return; }
            ui.perform("PUT", "/qris".into(), json!({"image": image}), "QRIS disimpan.");
        }>
            <h2>"Atur QRIS"</h2>
            <label>"Gambar QRIS"
                <input type="file" accept="image/*" on:change=move |e| image_input(e, ui, "qris")/>
            </label>
            {move || {
                let src = ui.image.get();
                if src.is_empty() { None } else { Some(view! { <img class="preview" src=src alt="QRIS"/> }) }
            }}
            <div class="actions">
                <button class="primary" type="submit" disabled=move || ui.busy.get()>"Simpan"</button>
                <button class="danger" type="button" on:click=move |_| {
                    if confirm("Hapus QRIS?") { ui.perform("DELETE", "/qris".into(), Value::Null, "QRIS dihapus."); }
                }>"Hapus QRIS"</button>
            </div>
        </form>
    }
}

#[component]
fn Receipt(ui: Ui) -> impl IntoView {
    view! {
        <div>
            <h2>"Struk Digital"</h2>
            {move || {
                let id = ui.selected.get();
                let order = ui.data.get().orders.into_iter().find(|o| o.id == id);
                match order {
                    Some(o) => view! {
                        <div class="receipt">
                            <h3>{format!("Pesanan dari {}", o.buyer_name)}</h3>
                            <p class="muted">{o.created_at}</p><p>{o.pickup_time}</p>
                            <p class="status">{o.status}</p>
                            {o.items.into_iter().map(|i| view! {
                                <div class="line"><span>{format!("{}× {}", i.qty, i.name)}</span>
                                    <strong>{domain::rupiah(i.price * i.qty as i64)}</strong></div>
                            }).collect_view()}
                            <div class="line total"><span>{format!("{} · {}", o.payment_method, o.payment_status)}</span>
                                <strong>{domain::rupiah(o.total)}</strong></div>
                        </div>
                    }.into_any(),
                    None => view! { <p class="muted">"Memuat struk…"</p> }.into_any(),
                }
            }}
        </div>
    }
}

#[component]
fn ReviewForm(ui: Ui) -> impl IntoView {
    view! {
        <form on:submit=move |e| {
            e.prevent_default();
            let id = ui.selected.get_untracked();
            let index = ui.review_index.get_untracked();
            ui.perform("POST", format!("/orders/{id}/items/{index}/review"),
                json!({"rating": ui.rating.get_untracked(), "comment": ui.comment.get_untracked()}), "Ulasan disimpan.");
        }>
            <h2>"Beri ulasan"</h2>
            <div class="stars">
                {(1u8..=5).map(|n| view! {
                    <button type="button" class:chosen=move || n <= ui.rating.get()
                        aria-label=format!("{n} bintang") on:click=move |_| ui.rating.set(n)>"★"</button>
                }).collect_view()}
            </div>
            <label>"Komentar"
                <textarea maxlength="1000" prop:value=move || ui.comment.get()
                    on:input=move |e| ui.comment.set(event_target_value(&e))></textarea>
            </label>
            <button class="primary" type="submit" disabled=move || ui.busy.get()>"Kirim ulasan"</button>
        </form>
    }
}

#[component]
fn Reviews(ui: Ui) -> impl IntoView {
    view! {
        <div><h2>"Ulasan Menu"</h2>
            {move || {
                let id = ui.selected.get();
                let menu = ui.data.get().menus.into_iter().find(|m| m.id == id);
                match menu {
                    Some(m) => view! {
                        <h3>{m.name}</h3>
                        {if m.reviews.is_empty() { Some(view! { <p class="muted">"Belum ada ulasan."</p> }) } else { None }}
                        {m.reviews.into_iter().map(|r| view! {
                            <div class="cart-line"><strong>{r.author}</strong>
                                <p class="accent">{format!("★ {}", r.rating)}</p><p>{r.comment}</p>
                                <small>{r.date}</small></div>
                        }).collect_view()}
                    }.into_any(),
                    None => view! { <p class="muted">"Menu tidak ditemukan."</p> }.into_any(),
                }
            }}
        </div>
    }
}
