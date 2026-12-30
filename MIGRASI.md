# JajanKu dengan frontend Rust

Versi ini memakai Rust untuk logika antarmuka (Leptos/WebAssembly), aturan bisnis, dan server. Browser tetap memerlukan HTML dan CSS untuk tampilan. Trunk menghasilkan berkas HTML dan JavaScript pemuat WebAssembly secara otomatis.

## Menjalankan di Windows

Jalankan perintah berikut dari folder `JajanKu-Rust` di PowerShell. Rust dan Cargo harus sudah terpasang.

```powershell
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
.\build-web.ps1 -Release
cargo run -p jajanku-server
```

Buka http://127.0.0.1:8080. Nama pengguna penjual bawaan adalah `penjual`. Jika kata sandi belum ditentukan, server mencetak kata sandi yang dibuat saat pertama kali dijalankan di terminal.

Setelah mengubah frontend, jalankan kembali `.\build-web.ps1 -Release`. Untuk build pengembangan yang lebih cepat, gunakan `.\build-web.ps1`.

## Struktur

- `crates/web` berisi antarmuka Rust dan CSS.
- `crates/domain` berisi aturan bisnis dan model data.
- `crates/server` berisi server dan penyimpanan SQLite.
- `web-dist` berisi hasil build frontend yang dilayani server.
- `static/index.html` disimpan sebagai referensi antarmuka lama.

Database lokal dan hasil build diabaikan oleh Git. Pengujian backend dapat dijalankan dengan `cargo test -p jajanku-domain -p jajanku-server`.
