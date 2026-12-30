use jajanku_server::{app, ensure_seller, AppState, Config, Store};
use std::env;
use std::process::ExitCode;

fn var(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

async fn run() -> Result<(), String> {
    let store = Store::open(&var("JAJANKU_DB", "jajanku.db")).map_err(|e| format!("{e:?}"))?;
    let user = var("JAJANKU_SELLER_USER", "penjual");
    let password = env::var("JAJANKU_SELLER_PASSWORD").ok();
    if password.as_deref().is_some_and(|p| p.len() < 8) {
        return Err("JAJANKU_SELLER_PASSWORD minimal 8 karakter.".into());
    }
    if let Some(generated) =
        ensure_seller(&store, &user, password.as_deref()).map_err(|e| format!("{e:?}"))?
    {
        println!("Akun penjual dibuat. Pengguna: {user}  Kata sandi: {generated}");
        println!("Simpan sekarang. Kata sandi tidak ditampilkan lagi.");
    }
    let config = Config {
        tz_hours: var("JAJANKU_TZ_HOURS", "7")
            .parse()
            .map_err(|_| "JAJANKU_TZ_HOURS harus angka.".to_string())?,
        cookie_secure: var("JAJANKU_COOKIE_SECURE", "0") == "1",
        static_dir: var("JAJANKU_STATIC", "web-dist"),
    };
    let addr = var("JAJANKU_ADDR", "127.0.0.1:8080");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("bind {addr}: {e}"))?;
    println!("JajanKu jalan di http://{addr}");
    axum::serve(listener, app(AppState::new(store, config)))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|e| e.to_string())
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
