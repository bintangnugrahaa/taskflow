# ARCHITECTURE.md — Peta Struktur & Alur Data

> Tujuan: AI tahu **di mana menaruh file baru** dan **bagaimana data mengalir**. Terakhir diperbarui: 2026-12-05.

## 1. Gambaran Besar

Satu package Rust, satu binary server. `cargo-leptos` membangun dua hasil dari kode yang sama:

```
                ┌─────────────────────── Browser ───────────────────────┐
                │  WASM (fitur `hydrate`): komponen Leptos, klien WS     │
                └───────┬─────────────────────────────────┬──────────────┘
                        │ HTML (SSR) + server function     │ WebSocket /ws
                        │ POST /api/<resource>/<action>    │ (hanya notifikasi)
                ┌───────▼─────────────────────────────────▼──────────────┐
                │  Server (fitur `ssr`): Axum + Leptos SSR + Tokio        │
                │                                                         │
                │  api/ (server fn) → server/authz → server/repo (SQLx)   │
                │                  ↘ server/notify → ws/hub → /ws          │
                └───────────────────────────┬─────────────────────────────┘
                                            │ SQLx
                                      ┌─────▼─────┐
                                      │ PostgreSQL │
                                      └────────────┘
```

Keputusan arsitektur (jangan diubah tanpa tanya):

| Keputusan | Pilihan |
|-----------|---------|
| Render | SSR + hydration (`cargo-leptos`), bukan CSR/Trunk |
| Komunikasi data | **Server function** Leptos (endpoint eksplisit, lihat `API.md`). Tanpa REST terpisah |
| Real-time | WebSocket `/ws`, **hanya** push notifikasi, satu arah (server → klien) |
| Auth | JWT di cookie `HttpOnly`, divalidasi di server tiap request |
| State server | `PgPool`, `Hub`, `Config` disediakan lewat konteks Leptos / state Axum |
| Layer | `api/` → `server/authz` → `server/repo`. Tanpa layer service tambahan |

## 2. Struktur Folder

```
taskflow/
├── AGENTS.md  PRD.md  TASKS.md  TECH_STACK.md
├── ARCHITECTURE.md  DATABASE.md  API.md  DESIGN.md
├── Cargo.toml  Cargo.lock  rust-toolchain.toml  rustfmt.toml
├── .env.example  .gitignore  .dockerignore
├── Dockerfile  docker-compose.yml
├── .github/workflows/ci.yml
├── migrations/                  # SQL forward-only: 0001_init.sql, ...
├── .sqlx/                       # cache query! (WAJIB di-commit)
├── public/                      # aset statis: fonts/
├── style/tailwind.css           # entry Tailwind 4 + token @theme (lihat DESIGN.md)
├── tests/                       # test integrasi server (butuh DB)
└── src/
    ├── main.rs                  # [ssr] entry server: config, tracing, pool, migrate, router, serve
    ├── lib.rs                   # deklarasi modul + fungsi hydrate()
    ├── app.rs                   # shell(), <App/>, <Router>/<Routes>
    │
    ├── models/                  # DTO bersama (serde) — dipakai server & browser
    │   ├── mod.rs  user.rs  board.rs  card.rs  comment.rs  notification.rs
    │
    ├── api/                     # SERVER FUNCTION (#[server]); satu file per resource
    │   ├── mod.rs  auth.rs  boards.rs  members.rs
    │   ├── lists.rs  cards.rs  comments.rs  notifications.rs
    │
    ├── components/              # komponen UI reusable (tanpa server fn, kecuali shell global)
    │   ├── mod.rs  navbar.rs  button.rs  modal.rs  toast.rs  role_badge.rs
    │   ├── board_column.rs  card_item.rs  card_modal.rs
    │   ├── comment_list.rs  members_modal.rs  notification_bell.rs
    │
    ├── pages/                   # komponen level route
    │   ├── mod.rs  login.rs  register.rs  boards.rs  board.rs  not_found.rs
    │
    ├── state/                   # konteks sisi klien
    │   ├── mod.rs
    │   ├── auth.rs              # user saat ini (Resource dari api::auth::me)
    │   └── notifications.rs     # klien WebSocket + daftar notifikasi (hanya hydrate)
    │
    └── server/                  # HANYA SERVER (`#[cfg(feature = "ssr")] mod server;`)
        ├── mod.rs
        ├── config.rs            # baca env → struct Config
        ├── db.rs                # buat PgPool, jalankan migrasi
        ├── error.rs             # AppError → ServerFnError
        ├── auth.rs              # buat/verifikasi JWT, cookie, current_user()
        ├── password.rs          # hash/verify Argon2
        ├── authz.rs             # require_role(), cek keanggotaan
        ├── validation.rs        # struct validator::Validate
        ├── notify.rs            # simpan notifikasi + dorong ke Hub
        ├── repo/                # SEMUA SQL ada di sini
        │   ├── mod.rs  users.rs  boards.rs  members.rs  lists.rs
        │   ├── cards.rs  comments.rs  notifications.rs
        └── ws/
            ├── mod.rs
            ├── hub.rs           # registry koneksi per user_id
            └── handler.rs       # handler GET /ws (axum::extract::ws)
```

## 3. Di Mana Menaruh File Baru?

| Kamu membuat… | Taruh di | Aturan |
|----------------|----------|--------|
| Tipe data yang lewat jaringan (DTO) | `src/models/<resource>.rs` | Hanya `serde`. Derive `sqlx::FromRow` hanya lewat `#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]` |
| Endpoint baru | `src/api/<resource>.rs` | `#[server(prefix = "/api", endpoint = "...", input = Json, output = Json)]` + `use leptos::server_fn::codec::Json;` (lihat `API.md`); catat di `API.md` **dulu** |
| Query SQL | `src/server/repo/<resource>.rs` | Hanya makro `query!`/`query_as!`; fungsi menerima `&PgPool` |
| Pengecekan hak akses | `src/server/authz.rs` | Satu tempat untuk semua aturan role |
| Validasi input | `src/server/validation.rs` | Struct `Validate`, dipanggil dari `api/` |
| Kirim notifikasi | `src/server/notify.rs` | Jangan memanggil `Hub` langsung dari `api/` |
| Komponen UI dipakai ≥ 2 tempat | `src/components/` | Satu komponen utama per file |
| Komponen UI khusus satu halaman | di file halamannya (`src/pages/`) sampai dipakai ≥ 2 tempat | |
| Helper non-komponen antar-halaman | `src/pages/mod.rs` | Mis. `auth_input_class`, `validate_email_field` untuk halaman auth |
| Halaman/route baru | `src/pages/` + daftarkan di `app.rs` | Tambahkan ke tabel route di `PRD.md` |
| Perubahan skema | `migrations/NNNN_nama.sql` + `DATABASE.md` | Jangan edit migrasi lama |
| Token warna/font | `style/tailwind.css` + `DESIGN.md` | |
| Test | unit test: `#[cfg(test)]` di file yang sama; integrasi: `tests/` | |

## 4. Aturan Dependensi Antar Modul

```
pages → components → models
pages → api → models
api   → server/{auth, authz, validation, repo, notify}   (hanya di dalam #[server] body, cfg ssr)
notify → repo + ws/hub
repo  → models (tipe) + sqlx
```

- `models/` tidak boleh meng-import apa pun dari `api/`, `components/`, `server/`.
- `components/` dan `pages/` **tidak pernah** meng-import `server/`.
- `components/` idealnya hanya menerima props/callback; pengecualian diizinkan untuk komponen shell global (mis. `Navbar` untuk `api::auth::logout` dan `NotificationBell` untuk `api::notifications::*`) agar logika global tidak diduplikasi di tiap halaman.
- `repo/` tidak boleh memanggil `authz`, `notify`, atau `Hub`. Ia hanya SQL dan helper murni terkait datanya.
- Di dalam `server/`, `validation` boleh memanggil helper murni seperti `repo::users::normalize_email` agar normalisasi tetap satu sumber.
- `authz` tidak boleh menulis data.
- Logika bisnis (siapa boleh apa, siapa dinotifikasi) ada di `api/` + `authz` + `notify`, bukan di komponen UI.

## 5. Alur Data Utama

### 5.1 Request biasa (contoh: pindah card)

```
Komponen (drop event)
  └→ ServerAction<MoveCard>  ──POST /api/cards/move──▶  api::cards::move_card
        1. current_user()           cookie → JWT → user_id          (server/auth)
        2. validasi input                                             (server/validation)
        3. board_id = repo::cards::board_id_of(card_id)
        4. authz::require_role(board_id, user_id, Member)             (server/authz)
        5. repo::cards::move_to(...)                                  (server/repo)
        6. return CardSummary
  ◀── hasil memperbarui sinyal/Resource di UI
```

### 5.2 Autentikasi

1. `auth/register` atau `auth/login` → verifikasi/hash dengan Argon2 → buat JWT (`sub` = user_id, `iat` = waktu terbit, `exp` = sekarang + `JWT_TTL_HOURS`).
2. Server menulis header `Set-Cookie: taskflow_session=<jwt>; HttpOnly; SameSite=Lax; Path=/; Max-Age=...` (+ `Secure` bila `COOKIE_SECURE=true`) melalui `expect_context::<ResponseOptions>().append_header(SET_COOKIE, ...)` (memakai `leptos_axum::ResponseOptions` dan `axum::http::header::SET_COOKIE`).
3. Setiap server function yang butuh login memanggil `current_user()`, yang membaca cookie via `leptos_axum::extract::<CookieJar>()` (`axum_extra::extract::cookie::CookieJar`); jika cookie hilang/tidak valid/kedaluwarsa → `AppError::Unauthenticated`.
4. `auth/logout` menimpa cookie dengan `Max-Age=0`.
5. UI: `state/auth.rs` memuat `auth/me`; halaman terproteksi mengarahkan ke `/login` bila hasilnya `None`.

### 5.3 Notifikasi real-time

```
api::cards::assign_card / api::comments::create_comment / api::members::add_member
  └→ server::notify::send(pool, hub, NewNotification{...})
        1. repo::notifications::insert(...)        ← SELALU disimpan
        2. bangun NotificationDto (join nama aktor/board/card)
        3. hub.send_to_user(recipient_id, json)    ← hanya jika online

Browser (hanya setelah hydrate, di Effect::new)
  └→ gloo-net WebSocket  ws(s)://<host>/ws   (cookie ikut terkirim otomatis)
        server: handler memverifikasi JWT dari cookie + header Origin sama dengan host
        server: Hub.register(user_id) → tulis event JSON ke socket
        klien : tambah ke daftar notifikasi, naikkan badge, tampilkan toast
        klien : putus → reconnect backoff 1s → 2s → 4s … maks 30s
```

- Format pesan WS: `{"type":"notification","data":<NotificationDto>}` (lihat `API.md`).
- `Hub` = `Mutex<HashMap<Uuid, Vec<(ConnId, UnboundedSender<String>)>>>`, disimpan di `Arc`. Satu instance server; **tanpa** Redis/pub-sub.
- Saat halaman dimuat, klien mengambil `notifications/list` dan `notifications/unread_count` lebih dulu, baru membuka WS. Notifikasi yang terlewat saat offline otomatis ada di daftar.

### 5.4 Posisi urutan (list & card)

Kolom `position` bertipe `DOUBLE PRECISION`. Klien menghitung posisi baru: rata-rata posisi dua tetangga; di ujung atas = `pertama - 1024`; di ujung bawah = `terakhir + 1024`; list kosong = `1024`. Server hanya menyimpan nilai yang dikirim (setelah validasi finite). Tidak ada rebalancing di MVP.

## 6. Bootstrap Server (`main.rs`, urutan)

1. `dotenvy::dotenv().ok()`
2. Inisialisasi `tracing_subscriber` (`EnvFilter` dari `RUST_LOG`)
3. Baca `Config` dari env (`expect` hanya di sini)
4. Buat `PgPool`, jalankan `sqlx::migrate!("./migrations")`
5. Buat `Arc<Hub>`
6. Bangun `Router` Axum: `GET /healthz`, `GET /ws`, `POST /api/{*fn_name}` (`leptos_axum::handle_server_fns_with_context`), route Leptos (`.leptos_routes_with_context(...)`), dan `.fallback(leptos_axum::file_and_error_handler_with_context(...))`, lalu `.layer(TraceLayer::...)` (ketiga handler Leptos/Axum tersebut wajib memakai varian `*_with_context` agar konteks tersedia)
7. `axum::serve` dengan graceful shutdown (`tokio::signal`)

Konteks yang di-`provide_context` ke server function dan SSR: `PgPool`, `Arc<Hub>`, `Config`.

## 7. Penanganan Error

- Server: satu enum `AppError` (`thiserror`) → `Unauthenticated`, `InvalidCredentials`, `Forbidden`, `NotFound`, `UserNotFound`, `Validation(String)`, `Conflict(String)`, `Internal(String)`.
- Konversi ke `ServerFnError::ServerError("KODE: pesan")` (kode: `UNAUTHENTICATED`, `FORBIDDEN`, `NOT_FOUND`, `VALIDATION`, `CONFLICT`, `INTERNAL`), yang di wire HTTP membalas status `500` `ServerError|KODE: pesan` (lihat `API.md` §1). `InvalidCredentials` memetakan ke kode `UNAUTHENTICATED` dengan pesan login generik. Detail error internal hanya di log, **jangan** dikirim ke klien.
- Klien: helper di `components/toast.rs` mem-match varian `ServerFnError::ServerError(msg)` (jangan pakai `.to_string()` mentah karena `Display` pada `server_fn` menambahkan prefix `"error running server function: "`), lalu mengurai prefix `KODE:` dan menampilkan pesan Indonesia yang ramah.
- Resource tidak ditemukan **dan** pengguna bukan anggota sama-sama dibalas `NOT_FOUND` (tidak membocorkan keberadaan board).

## 8. Keamanan Singkat

- Cookie `HttpOnly` + `SameSite=Lax` (mencegah CSRF lintas-situs untuk POST). Tidak ada token di `localStorage`.
- Handshake `/ws` menolak `Origin` yang tidak cocok dengan host.
- Semua SQL berparameter. Semua input divalidasi di server (validasi klien hanya UX).
- Kegagalan kredensial login (email tidak ditemukan atau password salah) selalu membalas pesan generik: "Email atau password salah" (setelah validasi format input).
- `JWT_SECRET` minimal 32 karakter; server menolak start jika lebih pendek.

## 9. Testing

- **Unit:** `authz` (matriks role), validasi, hitung posisi, JWT (buat → verifikasi → kedaluwarsa).
- **Integrasi (`tests/`):** repo + migrasi terhadap PostgreSQL nyata (service CI / `docker compose`), memakai `#[sqlx::test]` atau skema sementara.
- **Manual:** skenario 2 browser untuk notifikasi (lihat "Definisi MVP Selesai" di `PRD.md`).
- Tidak ada test E2E/browser otomatis di MVP.
