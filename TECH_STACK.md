# TECH_STACK.md — Kunci Versi

> Versi di bawah diverifikasi ke crates.io / npm pada **2026-12-03**. Jangan memakai versi lain, jangan menambah library lain, dan jangan mengandalkan ingatan tentang API-nya. Banyak crate di sini sudah melewati versi yang dikenal di tutorial lama.
>
> Tanda **[VERIFIKASI]** = API/fitur berubah di versi ini dan belum diuji di proyek. Cek `docs.rs/<crate>/<versi>` sebelum menulis kode, lalu catat hasilnya di sini.

## 1. Toolchain

| Alat | Versi | Catatan |
|------|-------|---------|
| Rust | **1.94.0** (minimum) | Dikunci di `rust-toolchain.toml`: `channel = "1.94.0"`, `components = ["rustfmt","clippy"]`, `targets = ["wasm32-unknown-unknown"]`. Syarat MSRV tertinggi: `sqlx` 0.9.1 (1.94) |
| `cargo-leptos` | **0.3.13** | `cargo install cargo-leptos --locked --version 0.3.13`. Mengunduh `wasm-bindgen-cli` dan Tailwind otomatis |
| `sqlx-cli` | **0.9.1** | `cargo install sqlx-cli --locked --version 0.9.1 --no-default-features --features rustls,postgres` |
| PostgreSQL | **17** | Image Docker `postgres:17-alpine` |
| Docker / Compose | Compose v2 | Perintah `docker compose` (bukan `docker-compose`) |
| Tailwind CSS | **4.3.5** | Dijalankan oleh `cargo-leptos` (standalone CLI). Tanpa Node/npm |

## 2. Dependency Rust (`Cargo.toml`)

Satu package, dua target build (`ssr` untuk server, `hydrate` untuk WASM). `Cargo.lock` **wajib di-commit**.

### Dipakai di server **dan** browser (non-optional)

| Crate | Versi | Fitur |
|-------|-------|-------|
| `leptos` | 0.8.23 | (fitur `ssr` / `hydrate` diatur lewat `[features]`) |
| `leptos_meta` | 0.8.7 | |
| `leptos_router` | 0.8.17 | |
| `serde` | 1.0.229 | `derive` |
| `serde_json` | 1.0.154 | |
| `uuid` | 1.29.3 | `serde` (tanpa `v4`; ID dibuat oleh PostgreSQL) |
| `chrono` | 0.4.45 | `serde` |
| `wasm-bindgen` | 0.2.130 | Untuk entry `hydrate()`. Versi akhir ditentukan `Cargo.lock`; `cargo-leptos` menyesuaikan CLI-nya |
| `web-sys` | 0.3.107 | Fitur `DataTransfer`, `DomRect` (ditambahkan di T-034 atas persetujuan manusia untuk HTML5 DnD lintas browser termasuk Firefox dan deteksi posisi drop) |
| `console_error_panic_hook` | 0.1.7 | Hanya `hydrate` |
| `gloo-net` | 0.8.0 | `websocket` (klien WebSocket di browser; hanya `hydrate`) |
| `futures-util` | 0.3.34 | Untuk `split()`, `StreamExt`, `SinkExt` |

### Hanya server (`optional = true`, aktif lewat fitur `ssr`)

| Crate | Versi | Fitur |
|-------|-------|-------|
| `axum` | 0.8.9 | `ws`, `macros` |
| `axum-extra` | 0.12.6 | `cookie` |
| `leptos_axum` | 0.8.10 | |
| `tokio` | 1.54.1 | `rt-multi-thread`, `macros`, `signal`, `sync`, `time` |
| `tower-http` | 0.7.1 | `trace` |
| `sqlx` | 0.9.1 | `default-features = false`, fitur: `runtime-tokio`, `tls-none`, `postgres`, `uuid`, `chrono`, `migrate`, `macros`, `json` |
| `jsonwebtoken` | 12.0.0 | **`rust_crypto`** (wajib memilih provider kripto; tanpa ini tidak jalan) |
| `argon2` | 0.6.0 | fitur default (mencakup `alloc`, `getrandom`, `password-hash`) |
| `validator` | 0.21.0 | `derive` |
| `tracing` | 0.1.44 | |
| `tracing-subscriber` | 0.3.23 | `env-filter` (`fmt` aktif via `default`) |
| `thiserror` | 2.0.21 | Untuk `AppError` |
| `dotenvy` | 0.15.7 | Muat `.env` saat dev |

### Dikunci tapi **TIDAK dipakai** di MVP

| Nama | Alasan |
|------|--------|
| `lettre` 0.11.25 | Email dikeluarkan dari MVP (lihat `PRD.md`). **Jangan** masukkan ke `Cargo.toml` sampai ada tugas resminya. Saat itu: fitur `tokio1-rustls-tls`, `smtp-transport`, `builder` |
| **Trunk** | Mode yang dipilih adalah SSR + `cargo-leptos` (satu binary). Trunk untuk CSR murni. **Jangan dipakai**, jangan buat `index.html` / `Trunk.toml` |

### Tambahan yang sengaja **tidak** dipakai
`rand` (argon2 menyediakan RNG sendiri), `anyhow`, `chrono-tz`, `reqwest`, `tower` langsung, `once_cell`/`lazy_static`, `dashmap`, library DnD, library UI.

### Kerangka `Cargo.toml` (acuan)

```toml
[package]
name = "taskflow"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
leptos = "0.8.23"
leptos_meta = "0.8.7"
leptos_router = "0.8.17"
serde = { version = "1.0.229", features = ["derive"] }
serde_json = "1.0.154"
uuid = { version = "1.29.3", features = ["serde"] }
chrono = { version = "0.4.45", features = ["serde"] }
wasm-bindgen = "0.2.130"
web-sys = { version = "0.3.107", features = ["DataTransfer", "DomRect"] }
console_error_panic_hook = { version = "0.1.7", optional = true }
gloo-net = { version = "0.8.0", features = ["websocket"], optional = true }
futures-util = "0.3.34"

leptos_axum = { version = "0.8.10", optional = true }
axum = { version = "0.8.9", features = ["ws", "macros"], optional = true }
axum-extra = { version = "0.12.6", features = ["cookie"], optional = true }
tokio = { version = "1.54.1", features = ["rt-multi-thread", "macros", "signal", "sync", "time"], optional = true }
tower-http = { version = "0.7.1", features = ["trace"], optional = true }
sqlx = { version = "0.9.1", default-features = false, features = ["runtime-tokio", "tls-none", "postgres", "uuid", "chrono", "migrate", "macros", "json"], optional = true }
jsonwebtoken = { version = "12.0.0", features = ["rust_crypto"], optional = true }
argon2 = { version = "0.6.0", optional = true }
validator = { version = "0.21.0", features = ["derive"], optional = true }
tracing = { version = "0.1.44", optional = true }
tracing-subscriber = { version = "0.3.23", features = ["env-filter"], optional = true }
thiserror = { version = "2.0.21", optional = true }
dotenvy = { version = "0.15.7", optional = true }

[features]
hydrate = ["leptos/hydrate", "dep:console_error_panic_hook", "dep:gloo-net"]
ssr = [
  "leptos/ssr", "leptos_meta/ssr", "leptos_router/ssr",
  "dep:leptos_axum", "dep:axum", "dep:axum-extra", "dep:tokio", "dep:tower-http",
  "dep:sqlx", "dep:jsonwebtoken", "dep:argon2", "dep:validator",
  "dep:tracing", "dep:tracing-subscriber", "dep:thiserror", "dep:dotenvy",
]

[package.metadata.leptos]
output-name = "taskflow"
site-root = "target/site"
site-pkg-dir = "pkg"
assets-dir = "public"
tailwind-input-file = "style/tailwind.css"
site-addr = "127.0.0.1:3000"
reload-port = 3001
bin-features = ["ssr"]
lib-features = ["hydrate"]
```

> Kerangka ini hanya titik awal. Jika `cargo leptos` mengeluh soal fitur/profil, perbaiki dan catat perubahannya di sini.
>
> **Catatan perubahan T-001 (2026-12-03):**
> - Di `[package.metadata.leptos]`, baris `tailwind-input-file = "style/tailwind.css"` sementara dikomentari hingga T-002 karena `cargo-leptos` 0.3.13 menjalankan `tailwindcss` saat `build`/`watch` dan gagal jika file `style/tailwind.css` belum ada (`Specified input file .\style\tailwind.css does not exist`).
> - Instalasi `cargo-leptos` 0.3.13 dari source membutuhkan toolchain lebih baru dari `1.94.0` (mis. `cargo +stable install cargo-leptos --locked --version 0.3.13`) karena dependency transitifnya (`cargo-util-schemas@0.14.3` / `kstring@2.0.5`) mensyaratkan `rustc` 1.96/1.97; selain itu `cargo-leptos` 0.3.13 mengunduh Tailwind CLI `v4.2.1` secara default kecuali `LEPTOS_TAILWIND_VERSION=v4.3.5` disetel.
>
> **Catatan perubahan T-034 (2026-12-20):**
> - Ditambahkan dependency langsung `web-sys = { version = "0.3.107", features = ["DataTransfer", "DomRect"] }` (versi sama dengan yang sudah ada di `Cargo.lock`) untuk mendukung `DragEvent::data_transfer()` (`set_data` wajib di Firefox) dan `Element::get_bounding_client_rect()` pada HTML5 drag-and-drop card & list.

## 3. Konfigurasi Lingkungan

`.env.example` (salin ke `.env`; jangan commit `.env`):

```env
DATABASE_URL=postgres://taskflow:taskflow@localhost:5432/taskflow
JWT_SECRET=ganti-dengan-string-acak-minimal-32-karakter
JWT_TTL_HOURS=168
COOKIE_SECURE=false          # true di produksi (HTTPS)
RUST_LOG=info,taskflow=debug,sqlx=warn
LEPTOS_SITE_ADDR=127.0.0.1:3000
```

## 4. Jebakan Versi (sering salah ditulis AI)

### Leptos 0.8 (bukan 0.6 / 0.7 lama)
- ❌ `cx: Scope`, `create_signal`, `create_rw_signal`, `create_resource`, `create_action`, `create_effect`
- ✅ `signal(0)`, `RwSignal::new(..)`, `Resource::new(source, fetcher)`, `Action::new(..)`, `ServerAction::<Fn>::new()`, `Effect::new(..)`
- Route memakai makro `path!`: `<Route path=path!("/boards/:id") view=BoardPage />`, di dalam `<Router>` dan `<Routes fallback=NotFound>`.
- Parameter route: `use_params_map()` / `#[derive(Params)]` + `use_params::<T>()`.
- Hydrate: entry `leptos::mount::hydrate_body(App)`; server memakai fungsi `shell(options)` yang merender `<!DOCTYPE html>`, `<HydrationScripts>`, `<AutoReload>`.
- Kode `Effect::new` **tidak berjalan di server**. Di situlah WebSocket klien dibuka.
- Server function: `#[server(prefix = "/api", endpoint = "...", input = Json, output = Json)]` + `Result<T, ServerFnError>`. Wajib impor `leptos::server_fn::codec::Json` karena tidak diekspor oleh `leptos::prelude::*`. Konvensi proyek ada di `API.md`.
- `leptos_axum` 0.8.10: `provide_context` untuk `PgPool`, `Arc<Hub>`, dan `Config` bekerja lewat closure `provide_ctx` yang diteruskan ke `.route("/api/{*fn_name}", post(|req| handle_server_fns_with_context(provide_ctx, req)))`, `.leptos_routes_with_context(...)`, dan `.fallback(file_and_error_handler_with_context(provide_ctx, shell))` (terbukti di T-004; rute statis server fn yang didaftarkan `leptos_routes_with_context` tidak bentrok dengan `/api/{*fn_name}` di Axum 0.8). Di dalam server fn: baca cookie lewat `leptos_axum::extract::<CookieJar>()` (`axum_extra::extract::cookie::CookieJar`) dan tulis `Set-Cookie` lewat `expect_context::<ResponseOptions>().append_header(axum::http::header::SET_COOKIE, ...)`. Di klien, match `ServerFnError::ServerError(msg)` alih-alih `.to_string()` karena `Display` menambah prefix `"error running server function: "`. Saat memakai `get_configuration(None)`, jalankan lewat `cargo-leptos` atau binary hasil `cargo-leptos` agar `LEPTOS_OUTPUT_NAME` tertanam; di runtime fungsi ini juga membaca `LEPTOS_ENV` (default `DEV`), `LEPTOS_SITE_ROOT` (default `target/site`), dan `LEPTOS_SITE_ADDR`.

### Axum 0.8 (bukan 0.7)
- ❌ Path `/:id` dan `/*rest` → ✅ `/{id}` dan `/{*rest}`
- ❌ `#[async_trait]` untuk extractor buatan sendiri → tidak diperlukan.
- `axum::serve(listener, app)` dengan `tokio::net::TcpListener`.
- WebSocket (`axum::extract::ws`): `Message::Text` membawa `Utf8Bytes`, konversi pakai `.into()`. Memecah socket: `let (mut tx, mut rx) = socket.split();`.

### SQLx 0.9
- **Terverifikasi di T-015 (2026-12-03):** `sqlx::query_as!` memetakan kolom ke struct via literal (tanpa perlu `FromRow`), `cargo sqlx prepare -- --features ssr` menulis metadata ke `.sqlx/`, dan `SQLX_OFFLINE=true cargo test --features ssr` berjalan bersama `#[sqlx::test]`.
- Makro `query!`/`query_as!` butuh `DATABASE_URL` saat compile **atau** folder `.sqlx/` + `SQLX_OFFLINE=true`.
- Harus memilih runtime + TLS lewat fitur (`runtime-tokio`, `tls-none`). Jika DB produksi butuh TLS, ganti fitur TLS dan catat di sini.
- Kolom `TIMESTAMPTZ` → `chrono::DateTime<chrono::Utc>`; `UUID` → `uuid::Uuid`.

### jsonwebtoken 12
- **Terverifikasi di T-014 (2026-12-03):** dengan fitur `rust_crypto` aktif (tanpa `aws_lc_rs`), `CryptoProvider::from_crate_features()` otomatis memilih `rust_crypto::DEFAULT_PROVIDER`.
- `EncodingKey::from_secret(&[u8])` dan `DecodingKey::from_secret(&[u8])` mengembalikan `Result` (menolak secret kosong).
- Klaim minimal: `sub`, `iat`, `exp`; algoritma: `HS256` saja (`Header::new(Algorithm::HS256)` + `Validation::new(Algorithm::HS256)`). `Validation` default memakai `leeway: 60` detik, sehingga `validation.leeway = 0` dan `validation.set_required_spec_claims(&["exp", "sub"])` memastikan token kedaluwarsa langsung ditolak (klaim `iat` tetap diwajibkan lewat field non-opsional pada struct `Claims`, karena `jsonwebtoken` 12 tidak memproses `"iat"` di `required_spec_claims`); timestamp memakai `jsonwebtoken::get_current_timestamp()`.

### argon2 0.6
- **Terverifikasi di T-013 (2026-12-03):** fitur default `argon2` 0.6.0 (`alloc`, `getrandom`, `password-hash`) memakai `password-hash` 0.6.1 + `phc` 0.6.1 + `getrandom` 0.4, sehingga **tidak** butuh crate `rand`, `OsRng`, maupun `SaltString` seperti tutorial 0.5.
- Impor `argon2::{Argon2, password_hash::{self, PasswordHasher, PasswordVerifier, phc::PasswordHash}}` (hindari `password_hash::PasswordHash` yang sudah `deprecated`).
- Hash: `Argon2::default().hash_password(password.as_bytes())?.to_string()` otomatis menghasilkan salt acak 16 byte via `getrandom` dan string PHC Argon2id v19 (`$argon2id$v=19$m=19456,t=2,p=1$...`).
- Verifikasi: `let parsed = PasswordHash::new(hash)?; Argon2::default().verify_password(password.as_bytes(), &parsed)` (`Err(password_hash::Error::PasswordInvalid)` berarti password salah; error lain berarti format/parameter hash rusak).
- Hashing maupun verifikasi Argon2id berat CPU/memori: jalankan keduanya di dalam `tokio::task::spawn_blocking`.

### validator 0.21
- **Terverifikasi di T-015 (2026-12-03):** `#[derive(Validate)]` mendukung `#[validate(length(min = ..., max = ..., message = "..."))]` (menghitung `.chars().count()` pada `String`/`str`, selaras dengan `char_length` PostgreSQL), `#[validate(email(message = "..."))]`, dan `ValidationErrors::field_errors()`.
- Dipakai hanya di sisi server (struct validasi di `src/server/validation.rs`).

### Tailwind 4 (bukan 3)
- ❌ `tailwind.config.js`, `@tailwind base;`, `@tailwind utilities;`
- ✅ File `style/tailwind.css` berisi `@import "tailwindcss";`, token di blok `@theme { ... }`, dan `@source "../src/**/*.rs";` agar class di file Rust terdeteksi.
- Penamaan utilitas berubah: `shadow-sm` → `shadow-xs`, `shadow` → `shadow-sm`, `rounded` → `rounded-sm`, `outline-none` → `outline-hidden`, `bg-gradient-*` → `bg-linear-*`.

### tracing
- Inisialisasi sekali di `main.rs`: `EnvFilter::builder().with_default_directive(LevelFilter::INFO.into()).from_env_lossy()` diteruskan ke `tracing_subscriber::fmt().with_env_filter(env_filter).init();`.
- Gunakan `tower_http::trace::TraceLayer` untuk log request.

## 5. CI (GitHub Actions)

File `.github/workflows/ci.yml`, trigger `push` dan `pull_request`:

1. Checkout; pasang Rust dari `rust-toolchain.toml` (+ target wasm); cache cargo.
2. Service `postgres:17` untuk test.
3. `cargo fmt --all -- --check`
4. `cargo clippy --features ssr -- -D warnings` (dengan `SQLX_OFFLINE=true`)
5. `cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings`
6. `sqlx migrate run` lalu `cargo sqlx prepare --check -- --features ssr` terhadap `DATABASE_URL` service postgres (pastikan `.sqlx/` mutakhir)
7. `cargo test --features ssr` dengan `SQLX_OFFLINE=true` dan `DATABASE_URL` ke service postgres
8. `cargo leptos build --release`

## 6. Docker

- **`Dockerfile`** multi-stage (+ `.dockerignore`): stage *builder* (`rust:1.94-bookworm`, pasang `cargo-leptos` 0.3.13 + target wasm, `SQLX_OFFLINE=true`, `LEPTOS_TAILWIND_VERSION=v4.3.5`, `cargo leptos build --release`) → stage *runtime* (`debian:bookworm-slim`, salin binary `target/release/taskflow` dan `target/site`). Jalankan sebagai user non-root.
- **`docker-compose.yml`**: service `db` (`postgres:17-alpine`, volume, healthcheck `pg_isready`) dan `app` (build dari `Dockerfile`, `depends_on: db: condition: service_healthy`, env dari `.env`, `LEPTOS_ENV=PROD`, `LEPTOS_SITE_ROOT=target/site`, `LEPTOS_SITE_ADDR=0.0.0.0:3000`, port `3000:3000`).
- Migrasi dijalankan otomatis saat startup lewat `sqlx::migrate!("./migrations")`.

## 7. Aturan Perubahan Versi

Menaikkan/menurunkan versi, atau menambah crate, hanya lewat tugas khusus di `TASKS.md` yang disetujui manusia. Setelah itu perbarui file ini, `Cargo.toml`, dan `Cargo.lock` sekaligus.
