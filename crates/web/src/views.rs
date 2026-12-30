use super::*;

fn confirm(message: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.confirm_with_message(message).ok())
        .unwrap_or(false)
}

fn average(menu: &Menu) -> f64 {
    if menu.reviews.is_empty() {
        0.0
    } else {
        menu.reviews.iter().map(|r| r.rating as f64).sum::<f64>() / menu.reviews.len() as f64
    }
}

#[component]
pub(super) fn Catalog(ui: Ui) -> impl IntoView {
    view! {
        <div class="toolbar">
            <div class="chips">
                {["Semua", CATEGORIES[0], CATEGORIES[1], CATEGORIES[2]].into_iter().map(|category| {
                    view! { <button class:active=move || ui.category.get() == category
                        on:click=move |_| ui.category.set(category.into())>{category}</button> }
                }).collect_view()}
            </div>
            <label class="sort">"Urutkan"
                <select prop:value=move || ui.sort.get() on:change=move |e| ui.sort.set(event_target_value(&e))>
                    <option value="default">"Urutan menu"</option>
                    <option value="cheap">"Termurah"</option>
                    <option value="expensive">"Termahal"</option>
                    <option value="rating">"Rating tertinggi"</option>
                </select>
            </label>
        </div>
        <div class="menu-grid">
            {move || {
                let category = ui.category.get();
                let query = ui.query.get().trim().to_lowercase();
                let mut menus = ui.data.get().menus.into_iter().filter(|m|
                    (category == "Semua" || m.category == category) &&
                    (query.is_empty() || m.name.to_lowercase().contains(&query))
                ).collect::<Vec<_>>();
                match ui.sort.get().as_str() {
                    "cheap" => menus.sort_by_key(|m| m.price),
                    "expensive" => menus.sort_by_key(|m| std::cmp::Reverse(m.price)),
                    "rating" => menus.sort_by(|a,b| average(b).total_cmp(&average(a))),
                    _ => {}
                }
                if menus.is_empty() { return view! { <p class="empty">"Menu tidak ditemukan."</p> }.into_any(); }
                menus.into_iter().map(|menu| {
                    let add = menu.clone();
                    let reviews = menu.clone();
                    let rating = if menu.reviews.is_empty() { "Belum diulas".into() }
                        else { format!("★ {:.1} ({} ulasan)", average(&menu), menu.reviews.len()) };
                    view! {
                        <article class="menu-card">
                            <div class="photo">
                                <img src=menu.image alt=menu.name.clone() loading="lazy"/>
                                <span class="badge">{if menu.in_stock { "Tersedia" } else { "Habis" }}</span>
                                <button class="badge rating" on:click=move |_| {
                                    ui.selected.set(reviews.id.clone()); ui.modal.set("reviews".into());
                                }>{rating}</button>
                            </div>
                            <div class="card-body">
                                <h3>{menu.name}</h3>
                                <div class="card-bottom"><strong>{domain::rupiah(menu.price)}</strong>
                                    <button class="primary" disabled=!menu.in_stock on:click=move |_| ui.add(&add)>"Tambah"</button>
                                </div>
                            </div>
                        </article>
                    }
                }).collect_view().into_any()
            }}
        </div>
    }
}

#[component]
pub(super) fn Orders(ui: Ui) -> impl IntoView {
    view! {
        <section>
            <div class="section-title"><h2>{move || if ui.seller.get() { "Pesanan masuk" } else { "Pesanan Saya" }}</h2></div>
            <div class="toolbar">
                <p class="muted">"Pantau status pesanan di sini."</p>
                <label class="sort">"Status"
                    <select prop:value=move || ui.filter.get() on:change=move |e| ui.filter.set(event_target_value(&e))>
                        <option>"Semua"</option>
                        {STEPS.into_iter().chain([domain::CANCELLED]).map(|s| view! { <option>{s}</option> }).collect_view()}
                    </select>
                </label>
            </div>
            <div class="order-grid">
                {move || {
                    let filter = ui.filter.get();
                    let query = ui.query.get().to_lowercase();
                    let orders = ui.data.get().orders.into_iter().filter(|o|
                        (filter == "Semua" || o.status == filter) &&
                        (query.is_empty() || o.buyer_name.to_lowercase().contains(&query) ||
                            o.items.iter().any(|i| i.name.to_lowercase().contains(&query)))
                    ).collect::<Vec<_>>();
                    if orders.is_empty() { return view! { <p class="empty">"Belum ada pesanan."</p> }.into_any(); }
                    orders.into_iter().map(|order| view! { <OrderCard ui order/> }).collect_view().into_any()
                }}
            </div>
        </section>
    }
}

#[component]
fn OrderCard(ui: Ui, order: Order) -> impl IntoView {
    let id = order.id.clone();
    let step = STEPS.iter().position(|s| *s == order.status);
    let cancel_id = id.clone();
    let refund_id = id.clone();
    let advance_id = id.clone();
    let receipt_id = id.clone();
    let proof_id = id.clone();
    let review_id = id.clone();
    let items = order.items.clone();
    let review_items = order.items.clone();
    let reorder_items = order.items.clone();
    let status = order.status.clone();
    let can_cancel = domain::can_buyer_cancel(&order);
    let next = step.and_then(|n| STEPS.get(n + 1)).copied();
    let refund = order.payment_status == domain::REFUND_PENDING;
    let has_proof = !order.payment_proof.is_empty();
    view! {
        <article class="panel order-card">
            <div class="order-head">
                <div><h2>{format!("Pesanan dari {}", order.buyer_name)}</h2>
                    <p class="muted">{order.created_at}</p><p class="accent">{order.pickup_time}</p></div>
                <span class="status">{order.status}</span>
            </div>
            <div class="steps">
                {STEPS.into_iter().enumerate().map(|(n, s)| view! {
                    <div class:done=step.is_some_and(|v| n <= v)><i></i><small>{s}</small></div>
                }).collect_view()}
            </div>
            <div class="items">
                {items.into_iter().map(|i| view! {
                    <div class="line"><span>{format!("{}× {}", i.qty, i.name)}
                        {if i.note.is_empty() { None } else { Some(view! { <small>{i.note}</small> }) }}</span>
                        <strong>{domain::rupiah(i.price * i.qty as i64)}</strong></div>
                }).collect_view()}
            </div>
            <div class="line total"><span>{format!("{} · {}", order.payment_method, order.payment_status)}</span>
                <strong>{domain::rupiah(order.total)}</strong></div>
            <div class="actions">
                <button on:click=move |_| { ui.selected.set(receipt_id.clone()); ui.modal.set("receipt".into()); }>"Struk Digital"</button>
                {if has_proof { Some(view! { <button on:click=move |_| {
                    let path = format!("/orders/{proof_id}/proof");
                    spawn_local(async move {
                        match api("GET", &path, Value::Null).await {
                            Ok(v) => { ui.image.set(v["paymentProof"].as_str().unwrap_or_default().into()); ui.modal.set("proof".into()); }
                            Err(e) => ui.notice(e),
                        }
                    });
                }>"Bukti QRIS"</button> }) } else { None }}
                {move || {
                    let reorder_items = reorder_items.clone();
                    if ui.seller.get() {
                    Some(view! {
                        {next.map(|s| {
                            let id = advance_id.clone();
                            view! { <button class="primary" on:click=move |_| ui.perform("PATCH",
                                format!("/orders/{id}/status"), json!({"status": s}), "Status diperbarui.")>{s}</button> }
                        })}
                        {if status != domain::CANCELLED && status != STEPS[3] {
                            let id = cancel_id.clone();
                            Some(view! { <button class="danger" on:click=move |_| {
                                if confirm("Batalkan pesanan ini?") { ui.perform("PATCH", format!("/orders/{id}/status"), json!({"status": domain::CANCELLED}), "Pesanan dibatalkan."); }
                            }>"Batalkan"</button> })
                        } else { None }}
                        {if refund {
                            let id = refund_id.clone();
                            Some(view! { <button class="primary" on:click=move |_| {
                                if confirm("Konfirmasi dana sudah dikembalikan?") {
                                    ui.perform("POST", format!("/orders/{id}/refund-done"), Value::Null, "Pengembalian dana dikonfirmasi.");
                                }
                            }>"Dana dikembalikan"</button> })
                        } else { None }}
                    }.into_any())
                } else {
                    let id = cancel_id.clone();
                    Some(view! {
                        <button class="primary" on:click=move |_| {
                            for item in &reorder_items {
                                if let Some(m) = ui.data.get_untracked().menus.iter().find(|m| m.id == item.menu_id && m.in_stock) {
                                    for _ in 0..item.qty { ui.add(m); }
                                }
                            }
                            ui.modal.set("cart".into());
                        }>"Pesan Lagi"</button>
                        {if can_cancel { Some(view! { <button class="danger" on:click=move |_| {
                            if confirm("Batalkan pesanan ini?") { ui.perform("POST", format!("/orders/{id}/cancel"), Value::Null, "Pesanan dibatalkan."); }
                        }>"Batalkan"</button> }) } else { None }}
                        {if status == STEPS[3] {
                            Some(view! { <div class="review-actions">
                                {review_items.iter().enumerate().filter(|(_, i)| !i.reviewed).map(|(index, i)| {
                                    let id = review_id.clone();
                                    view! { <button on:click=move |_| {
                                        ui.selected.set(id.clone()); ui.review_index.set(index);
                                        ui.rating.set(5); ui.comment.set(String::new()); ui.modal.set("review".into());
                                    }>{format!("Ulas {}", i.name)}</button> }
                                }).collect_view()}
                            </div> })
                        } else { None }}
                    }.into_any())
                    }
                }}
            </div>
        </article>
    }
}
