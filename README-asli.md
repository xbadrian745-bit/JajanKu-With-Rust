# JajanKu (Rust)

Backend Rust (Axum + SQLite) untuk aplikasi pesan kantin JajanKu. Tampilan tetap
satu file HTML di `static/index.html`, tapi data pesanan, menu, stok, QRIS,
laporan, dan login penjual sekarang ada di server.

## Jalankan

```sh
JAJANKU_SELLER_PASSWORD='kata-sandi-kamu' cargo run --release -p jajanku-server
# buka http://127.0.0.1:8080
```

Tanpa `JAJANKU_SELLER_PASSWORD`, kata sandi acak dibuat saat pertama jalan dan
dicetak sekali di terminal. Pengguna bawaan: `penjual`.

| Variabel | Bawaan | Arti |
|---|---|---|
| `JAJANKU_ADDR` | `127.0.0.1:8080` | alamat dengar |
| `JAJANKU_DB` | `jajanku.db` | berkas SQLite |
| `JAJANKU_STATIC` | `static` | folder halaman |
| `JAJANKU_SELLER_USER` | `penjual` | nama pengguna penjual |
| `JAJANKU_SELLER_PASSWORD` | acak | minimal 8 karakter; mengganti kata sandi tersimpan |
| `JAJANKU_TZ_HOURS` | `7` | zona waktu untuk jam pesanan dan "hari ini" |
| `JAJANKU_COOKIE_SECURE` | `0` | isi `1` bila dilayani lewat HTTPS |

Pasang HTTPS (reverse proxy) sebelum dipakai di jaringan sekolah/publik, dan isi `JAJANKU_COOKIE_SECURE=1`.

## Struktur

- `crates/domain`: aturan bisnis murni (status, pembatalan, refund, ulasan, laporan). Tanpa I/O.
- `crates/server`: HTTP API, SQLite, sesi penjual (argon2 + cookie HttpOnly SameSite=Strict).
- `static/index.html`: tampilan, memanggil `/api/*`.
- `tools/oracle.js`: merekam hasil JS asli ke `crates/domain/tests/golden.json`.
- `tools/e2e.js`: uji browser (Playwright).

## Uji

```sh
cargo test        # 10 unit + 1 paritas vs JS + 6 uji API
```

`tests/parity.rs` memutar ulang skenario yang sama di Rust dan membandingkan
pesanan, menu, ulasan, dan angka laporan dengan hasil JS asli.

## Beda dengan versi JS (pengerasan)

- Harga, nama, total, nomor pesanan, dan status dihitung server, bukan dari klien.
- Pesanan yang sudah dibatalkan tidak bisa diaktifkan lagi; ulasan hanya setelah Selesai dan sekali per item.
- Pembeli hanya melihat pesanannya sendiri (token acak per browser). Ini bukan akun: hapus data browser berarti riwayat pesanan tidak terlihat lagi.
- Batas panjang nama, catatan, ulasan; jumlah 1 sampai 20; login dibatasi 5 gagal per menit.
- Data lama di localStorage versi JS tidak dipindahkan.

## Belum ada

- Pembatasan laju untuk pembuatan pesanan (endpoint publik bisa dibanjiri).
- Kartu laporan di halaman masih dihitung di browser (memakai tanggal browser); `GET /api/report` sudah ada di server.
- Ganti kata sandi dari UI: jalankan ulang server dengan `JAJANKU_SELLER_PASSWORD` baru.
