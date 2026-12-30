# JajanKu

Aplikasi pemesanan kantin dengan antarmuka Rust (Leptos/WebAssembly), server Axum, dan SQLite.

## Jalankan di Windows

Pasang Rust dan Trunk bila belum tersedia. Dari folder proyek di PowerShell, jalankan

```powershell
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
.\build-web.ps1
cargo run -p jajanku-server
```

Buka http://127.0.0.1:8080. Untuk masuk sebagai penjual, gunakan nama pengguna `penjual` dan kata sandi yang dicetak server saat pertama dijalankan.

Lihat [MIGRASI.md](MIGRASI.md) untuk struktur dan pilihan build. README versi sebelumnya disimpan di [README-asli.md](README-asli.md).

## Pengujian

```powershell
cargo test -p jajanku-domain -p jajanku-server
cargo check -p jajanku-web --target wasm32-unknown-unknown
```
