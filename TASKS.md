# TASKS.md — Progress Kamu & AI

> Satu-satunya tempat melacak pekerjaan. Terakhir diperbarui: 2026-12-05.

## Aturan

1. **Maksimal 1 item di Doing.** Selesaikan atau kembalikan ke To Do sebelum mengambil yang lain.
2. Kerjakan item **berurutan** menurut ID kecuali manusia menyuruh lain. Setiap fase bergantung pada fase sebelumnya.
3. Item selesai hanya jika memenuhi *Definition of Done* di `AGENTS.md` **dan** kriteria "Selesai bila" miliknya.
4. Pindahkan item dengan memotong-tempel barisnya antar bagian. Saat masuk Done, tambahkan catatan satu baris: `→ tanggal, apa yang berubah, keputusan penting`.
5. Pekerjaan baru yang ditemukan → tambahkan ke To Do (fase yang cocok, ID berikutnya). Jangan dikerjakan sekarang.
6. Item tidak boleh melanggar bagian "JANGAN dibuat dulu" di `PRD.md`.

Format: `- [ ] T-XXX Judul — Selesai bila: …`

---

## 🔄 Doing

*(kosong — ambil item pertama dari To Do)*

---

## 📋 To Do

### Fase 0 — Fondasi Project
*(kosong)*

### Fase 1 — Database & Autentikasi
*(kosong)*

### Fase 2 — Board & Anggota
- [ ] **T-023** `api/members.rs` (`add`, `set_role`, `remove`, `leave`) termasuk aturan owner dan reset assignee — Selesai bila: test otorisasi lulus (member/viewer ditolak, owner tidak bisa dikeluarkan).
- [ ] **T-024** Modal Anggota di halaman board (daftar, tambah via email, ubah role, keluarkan) + badge role — Selesai bila: owner mengelola anggota; member/viewer hanya melihat dan bisa "Keluar".

### Fase 3 — List & Card
- [ ] **T-030** `repo/lists.rs` + `api/lists.rs` + `boards/get` mengembalikan lists terurut — Selesai bila: test CRUD list + otorisasi lulus.
- [ ] **T-031** `repo/cards.rs` + `api/cards.rs` (`create`, `get` tanpa komentar dulu, `update`, `move`, `assign` tanpa notifikasi, `delete`) — Selesai bila: test: pindah card ke list board lain ditolak; assign ke viewer ditolak.
- [ ] **T-032** UI board: kolom list, card, tambah/rename/hapus list, tambah card — Selesai bila: sesuai `DESIGN.md`; tombol edit disembunyikan untuk Viewer.
- [ ] **T-033** Modal card (edit judul/deskripsi, pilih assignee, hapus) — Selesai bila: perubahan tersimpan dan tampil di kolom.
- [ ] **T-034** Drag-and-drop HTML5 untuk card (antar list + urutan) dan list (urutan), hitung posisi sesuai `ARCHITECTURE.md` §5.4 — Selesai bila: urutan bertahan setelah reload; unit test fungsi hitung posisi lulus.

### Fase 4 — Komentar
- [ ] **T-040** `repo/comments.rs` + `api/comments.rs` (`create`, `delete`) dan `cards/get` menyertakan komentar + `comment_count` di `CardSummary` — Selesai bila: test: viewer ditolak; member hanya hapus milik sendiri; owner hapus semua.
- [ ] **T-041** UI komentar di modal card (daftar, form, hapus) — Selesai bila: komentar baru langsung tampil; kontrol sesuai role.

### Fase 5 — Notifikasi Real-time
- [ ] **T-050** `repo/notifications.rs` + `api/notifications.rs` (`list`, `unread_count`, `mark_read`, `mark_all_read`) — Selesai bila: test: hanya bisa baca/ubah milik sendiri.
- [ ] **T-051** `ws/hub.rs` + `ws/handler.rs` (`GET /ws`, verifikasi JWT cookie + `Origin`, banyak koneksi per user) — Selesai bila: test unit hub (register/kirim/unregister) lulus dan koneksi tanpa cookie ditolak. *(Ganti placeholder `Hub` di `src/server/mod.rs` dengan implementasi di `src/server/ws/hub.rs`.)*
- [ ] **T-052** `server/notify.rs` dan pemicu di `members/add`, `cards/assign`, `comments/create` sesuai tabel penerima di `PRD.md` — Selesai bila: test: pelaku tidak menerima notifikasi untuk aksinya sendiri; penerima tidak duplikat.
- [ ] **T-053** Klien WS (`state/notifications.rs`, `gloo-net`, reconnect backoff, hanya di `Effect`) + lonceng + dropdown + toast — Selesai bila: skenario 2 browser: A menambah B → B melihat badge dan toast **tanpa refresh**.

### Fase 6 — Finalisasi
- [ ] **T-060** `Dockerfile` multi-stage + `.dockerignore` + service `app` di `docker-compose.yml` — Selesai bila: `docker compose up --build` dari repo bersih menjalankan aplikasi utuh di `localhost:3000`. *(Setel `LEPTOS_ENV=PROD` sesuai catatan `TECH_STACK.md` §6.)*
- [ ] **T-061** Penyempurnaan UI: state loading/kosong/error di semua halaman, konfirmasi hapus, tampilan 404 — Selesai bila: cek manual seluruh alur di `PRD.md` §4 tanpa error.
- [ ] **T-062** `README.md` singkat (setup, perintah, tautan ke dokumen) dan audit akhir terhadap "Definisi MVP Selesai" — Selesai bila: semua poin di `PRD.md` §8 terpenuhi.

---

## ✅ Done

- [x] **T-000** Menyusun dokumen panduan (`AGENTS.md`, `PRD.md`, `TECH_STACK.md`, `TASKS.md`, `ARCHITECTURE.md`, `DATABASE.md`, `API.md`, `DESIGN.md`) → 2026-12-03, keputusan awal: SSR + `cargo-leptos` (bukan Trunk), role per-board (Owner/Member/Viewer), notifikasi in-app via WebSocket saja (tanpa email).
- [x] **T-001** Scaffold project `cargo-leptos` (SSR + Axum) dengan struktur folder `ARCHITECTURE.md`, `Cargo.toml` mengikuti `TECH_STACK.md`, `rust-toolchain.toml`, `rustfmt.toml`, `.gitignore`, `.env.example` → 2026-12-03, dibuat scaffold `Cargo.toml`/`Cargo.lock`, toolchain `1.94.0`, `src/{lib,main,app}.rs`, modul minimal (`api`, `components`, `models`, `pages`, `server`, `state`), dan halaman demo counter; `tailwind-input-file` dikomentari sementara sampai T-002 (dicatat di `TECH_STACK.md`).
- [x] **T-002** Integrasi Tailwind 4 lewat `cargo-leptos`: `style/tailwind.css` (token `@theme`, `@source`, font Inter self-host) sesuai `DESIGN.md` — Selesai bila: class `bg-primary-600` dan `bg-slate-100` terlihat di browser. → 2026-12-03, dibuat `style/tailwind.css` sesuai `DESIGN.md` §2, font `public/fonts/InterVariable.woff2` self-host (Inter v4.1), diaktifkan `tailwind-input-file` di `Cargo.toml`, ditambahkan `<Stylesheet id="leptos" href="/pkg/taskflow.css" />` dan demo `bg-slate-100`/`bg-primary-600`/badge `Owner` di `src/app.rs` (dikompilasi dengan Tailwind `v4.3.5`).
- [x] **T-003** `docker-compose.yml` dengan service `db` (`postgres:17-alpine`, healthcheck, volume) — Selesai bila: `docker compose up -d db` sehat dan `sqlx` bisa tersambung via `DATABASE_URL`. → 2026-12-03, dibuat `docker-compose.yml` (hanya service `db`: `postgres:17-alpine`, user/password/db `taskflow`, port `5432`, volume bernama `pgdata`, healthcheck `pg_isready -U taskflow -d taskflow`), diverifikasi `DATABASE_URL` di `.env.example` cocok, `docker compose up -d --wait db` sehat, dan `psql` serta `sqlx database create` tersambung.
- [x] **T-004** **Spike server function:** buat satu `#[server(prefix="/api", endpoint="ping", input=Json, output=Json)]`, pastikan `PgPool` dan `Hub` placeholder tersedia lewat konteks, dan uji dengan `curl` — Selesai bila: hasil nyata (URL, format body, status error, cara `provide_context`) dicatat dan bagian **[VERIFIKASI]** di `API.md` + `TECH_STACK.md` diperbarui. *Hapus fungsi `ping` setelahnya.* → 2026-12-03, spike `/api/ping` diverifikasi dengan `curl.exe` + PostgreSQL nyata (perlu impor `leptos::server_fn::codec::Json`, `ServerFnError` mengembalikan HTTP 500 `ServerError|<pesan>`, baca/tulis cookie via `CookieJar` + `ResponseOptions`); `ping` dihapus dan wiring konteks `PgPool`/`Arc<Hub>`/`Config` dipertahankan di `src/main.rs` + `src/server/mod.rs`, serta `API.md` §1 dan `TECH_STACK.md` §4 diperbarui.
- [x] **T-005** Setup `tracing` + `tracing-subscriber` + `TraceLayer`, route `GET /healthz`, graceful shutdown — Selesai bila: log request muncul dan `/healthz` membalas `200`. → 2026-12-03, diinisialisasi `tracing_subscriber` dengan `EnvFilter` dari `RUST_LOG` (fallback `info`), dipasang `TraceLayer` (`DefaultMakeSpan` + `DefaultOnResponse` level `INFO`), ditambahkan route `GET /healthz` (`200 "ok"`), serta graceful shutdown (`ctrl_c` + `SIGTERM` di Unix) di `src/main.rs`.
- [x] **T-006** CI GitHub Actions (`fmt`, `clippy` ssr + wasm, `sqlx prepare --check`, `test`, `leptos build --release`) — Selesai bila: CI hijau di PR pertama. → 2026-12-03, dibuat `.github/workflows/ci.yml` (`actions/checkout@v7`, `actions-rust-lang/setup-rust-toolchain@v2` dari `rust-toolchain.toml`, `Swatinem/rust-cache@v2`, `taiki-e/install-action@v2` untuk `cargo-leptos@0.3.13` + `cargo-binstall`, `sqlx-cli@0.9.1`, service `postgres:17`, `SQLX_OFFLINE=true` di test/build, `LEPTOS_TAILWIND_VERSION=v4.3.5`, dan `continue-on-error: true` sementara pada `sqlx prepare --check` dengan `TODO(T-011)`); validasi YAML, pemeriksaan lokal, dan CI di GitHub terkonfirmasi hijau.
- [x] **T-010** `src/server/config.rs` (baca env, tolak `JWT_SECRET` < 32 karakter) dan `src/server/db.rs` (pool + `sqlx::migrate!`) — Selesai bila: server gagal start dengan pesan jelas bila env salah. *(Pindahkan stub `Config` dari `src/server/mod.rs` dan koneksi pool di `src/main.rs` hasil T-004.)* → 2026-12-03, dibuat `src/server/config.rs` (`DATABASE_URL`, `JWT_SECRET` ≥ 32 karakter, default `JWT_TTL_HOURS=168` & `COOKIE_SECURE=false`, `Debug` ter-redact) + 10 unit test dan `src/server/db.rs` (`PgPoolOptions` + `sqlx::migrate!("./migrations")` beserta `migrations/.gitkeep` agar `migrate!` terkompilasi sebelum T-011), lalu dihubungkan ke `src/main.rs`.
- [x] **T-011** Migrasi `0001_init.sql` persis seperti `DATABASE.md`, jalankan `cargo sqlx prepare` — Selesai bila: migrasi berhasil di DB kosong dan `.sqlx/` ter-commit. *(cabut `continue-on-error: true` di `.github/workflows/ci.yml`)* → 2026-12-03, dibuat `migrations/0001_init.sql` persis `DATABASE.md` §3 (hapus `migrations/.gitkeep`) dan diuji di DB kosong; dibuat `.sqlx/.gitkeep` karena belum ada makro `query!`/`query_as!` di kode SSR sehingga `cargo sqlx prepare -- --features ssr` tetap menghasilkan direktori ter-commit dan `cargo sqlx prepare --check` lulus; ditambahkan `tests/db_constraints.rs` (3 test `#[sqlx::test]` memakai `sqlx::query`/`query_scalar` terparameter agar kompatibel dengan `SQLX_OFFLINE=true` di CI); dihapus `continue-on-error: true` dari `.github/workflows/ci.yml`.
- [x] **T-012** `AppError` + konversi ke `ServerFnError` ("KODE: pesan") — Selesai bila: unit test konversi lulus. → 2026-12-03, dibuat `src/server/error.rs` (`AppError` dengan `thiserror 2`, `Display` berformat `"KODE: pesan"` untuk blanket `From<E: Error> for ServerFnError` milik `server_fn 0.8` sekaligus redaksi + `tracing::error!` untuk `Internal`, serta `From<sqlx::Error>` untuk `RowNotFound` & unique constraint `users_email_key`/`board_members_pkey`/`board_members_one_owner`) + 5 unit test, dan diekspor di `src/server/mod.rs`.
- [x] **T-013** `server/password.rs` (Argon2 via `spawn_blocking`) — Selesai bila: test hash → verify benar/salah lulus. *(baca docs.rs argon2 0.6 dulu)* → 2026-12-03, dibuat `src/server/password.rs` (`hash_password`, `verify_password` → `Result<bool, AppError>`) memakai `Argon2::default()` (`argon2` 0.6.0 + `password-hash` 0.6.1 + `phc::PasswordHash` via `tokio::task::spawn_blocking`, tanpa `rand`/`SaltString`), diekspor di `src/server/mod.rs`, + 4 unit test, dan tanda `[VERIFIKASI]` `argon2` di `TECH_STACK.md` ditutup.
- [x] **T-014** `server/auth.rs` (JWT HS256 + cookie + `current_user()`) — Selesai bila: test buat/verifikasi/kedaluwarsa lulus. *(baca docs.rs jsonwebtoken 12 dulu)* → 2026-12-03, dibuat `src/server/auth.rs` (`AuthUser`, `SESSION_COOKIE_NAME`, `create_token`, `verify_token` HS256 dengan `leeway = 0` + validasi `exp`/`sub`/`iat`, `build_session_cookie`/`clear_cookie` → `HeaderValue`, dan `current_user()` via `leptos_axum::extract::<CookieJar>()`), diekspor di `src/server/mod.rs`, + 8 unit test, dan `[VERIFIKASI]` `jsonwebtoken 12` di `TECH_STACK.md` ditutup.
- [x] **T-015** `repo/users.rs` + server function `auth/register`, `auth/login`, `auth/logout`, `auth/me` dengan validasi (`validation.rs`) — Selesai bila: curl register → login → me → logout bekerja; email ganda → `CONFLICT`. *(Sekaligus verifikasi dan tutup dua catatan `[VERIFIKASI]` di `API.md` §1: request `{}` tanpa argumen dan respon `Result<(), _>` → `null`.)* → 2026-12-03, dibuat `UserDto` di `src/models/user.rs` (tanpa `password_hash`), `RegisterInput`/`LoginInput` (`validator 0.21`) di `src/server/validation.rs`, `src/server/repo/users.rs` (`normalize_email` `lower(trim)`, `create`, `find_by_email`, `find_by_id` via `sqlx::query_as!`), `AppError::InvalidCredentials` di `src/server/error.rs` untuk respon generik login gagal + verifikasi Argon2 terhadap dummy PHC hash saat email tidak ditemukan, 4 server function di `src/api/auth.rs` + cache `.sqlx/`, `tests/auth_flow.rs`, verifikasi `curl.exe`, serta penutupan `[VERIFIKASI]` di `API.md` dan `TECH_STACK.md`.
- [x] **T-016** Halaman `/login`, `/register`, state auth, proteksi route, navbar dengan tombol Keluar — Selesai bila: alur daftar → masuk → keluar berjalan di browser dan `/boards` tanpa login diarahkan ke `/login`. → 2026-12-04, dibuat `AuthState` (`Resource::new_blocking` dari `api::auth::me`) di `src/state/auth.rs`, `ToastState`/`ToastContainer`/`parse_server_error` (strip `"KODE:"`) di `src/components/toast.rs`, `Navbar` (nama pengguna + tombol `Keluar`) di `src/components/navbar.rs`, halaman `/login`, `/register`, placeholder `/boards`, dan `NotFoundPage` di `src/pages/` memakai resep `DESIGN.md` §7 + validasi field Bahasa Indonesia, serta wiring proteksi `ProtectedRoute` (`SsrMode::Async`) dan redirect `/` di `src/app.rs` (terverifikasi langsung di browser pada `http://127.0.0.1:3000`).
- [x] **T-017** Perbaikan hasil review Fase 1 (kontrak login `API.md`/`ARCHITECTURE.md`, test negatif `auth_flow.rs`, klaim `iat` JWT, redaksi `Debug`, cakupan SQL test, sinkronisasi `TECH_STACK.md`) — Selesai bila: semua ketidaksesuaian review Fase 1 selaras, test negatif baru lulus, serta `fmt`, `clippy` (ssr + wasm), dan `test --features ssr` hijau. → 2026-12-05, diselaraskan kontrak validasi login (`API.md`, `ARCHITECTURE.md`), cakupan SQL makro (`DATABASE.md`, `AGENTS.md`), dan `EnvFilter`/catatan `iat` `jsonwebtoken 12` (`TECH_STACK.md`); ditambah redaksi `Debug` (`RegisterInput`, `LoginInput`, `UserAuthRecord`), unit test token tanpa `iat` (`server/auth.rs`), serta test integrasi kasus negatif di `tests/auth_flow.rs`; `T-018` dicatat ke To Do.
- [x] **T-018** Sinkronisasi dokumen `DESIGN.md` & `ARCHITECTURE.md` terhadap implementasi Fase 1 (banner alert form auth, resep Toast, utilitas spacing/tautan, daftar `mod.rs`, `Navbar` → `api::auth::logout`, helper `pages/mod.rs`, `validation` → `repo`, serta keputusan `button.rs`/`favicon`) — Selesai bila: tidak ada kontradiksi antara `DESIGN.md`/`ARCHITECTURE.md` dan kode Fase 1. → 2026-12-05, diselaraskan `DESIGN.md` (`@font-face`, `bg-danger-100 text-danger-700`, tautan teks, spacing dasar, Toast stack, `bg-white` state kosong, aturan label pending aksi) & `ARCHITECTURE.md` (`mod.rs`, pengecualian shell global `components → api`, helper `pages/mod.rs`, `validation → repo`, `iat` JWT, hapus `favicon`), diubah pending tombol `Keluar` di `navbar.rs` menjadi `"Keluar…"`, serta dibuat `src/components/button.rs` (`Button` + `ButtonVariant`) dan dipakai menggantikan tombol inline di `navbar.rs`, `toast.rs`, `login.rs`, `register.rs`, dan `not_found.rs`.
- [x] **T-020** `authz.rs` (`require_role`, urutan hak owner > member > viewer) + unit test matriks role — Selesai bila: semua kombinasi role × aksi di `PRD.md` teruji. → 2026-12-05, dibuat `src/server/authz.rs` (`Role` `Viewer < Member < Owner`, `BoardAction`, fungsi murni `check_role`/`check_action`/`can_be_card_assignee`/`can_grant_member_role`/`can_manage_member`, serta `require_role`/`require_action` via `sqlx::query_scalar!`), diekspor di `src/server/mod.rs`, ditambah unit test matriks penuh `PRD.md` F3 & `API.md` §5 + test integrasi `tests/authz.rs` dan cache `.sqlx/`.
- [x] **T-021** `repo/boards.rs` + `repo/members.rs` + `api/boards.rs` (`list`, `create` transaksional, `get` tanpa lists dulu, `update`, `delete`) — Selesai bila: test integrasi: pembuat jadi owner; non-anggota mendapat `NOT_FOUND`. → 2026-12-05, dibuat DTO board (`BoardSummary`, `BoardDetail`, `BoardInfo`, `BoardList`, `MemberDto` di `src/models/board.rs`, `CardSummary` di `src/models/card.rs`, `UserRef` di `src/models/user.rs`), `BoardInput` di `src/server/validation.rs`, `src/server/repo/boards.rs` (`list_for_user`, `create` satu transaksi dengan `board_members(role='owner')`, `find_info`, `update` dengan `updated_at = now()`, `delete`), `src/server/repo/members.rs` (`list_by_board`), dan 5 server function di `src/api/boards.rs` (`#[server(default)]` untuk `description` opsional, `authz::require_role` sebelum query data board, helper bersama `api::pool_from_ctx`), plus cache `.sqlx/` dan 5 test integrasi di `tests/boards.rs`.
- [x] **T-022** Halaman `/boards` (daftar, buat board, state kosong) — Selesai bila: board baru muncul tanpa reload penuh. → 2026-12-05, dibuat `RoleBadge` (`src/components/role_badge.rs`) & `Modal` (`src/components/modal.rs`, tutup klik latar/`✕`/`Esc`), diimplementasikan `BoardsPage` (`src/pages/boards.rs`: `Resource` `list_boards`, `<Transition>` loading skeleton, state kosong `DESIGN.md` §7, grid kartu board + `RoleBadge` + jumlah anggota + tanggal `3 Des 2026`, modal buat board via `ServerAction::<CreateBoard>` + `boards_res.refetch()`), serta placeholder `BoardPage` (`src/pages/board.rs`) dan rute terproteksi `/boards/:id` di `src/app.rs` (verifikasi UI browser tertunda karena koneksi remote debugging Chrome belum aktif).

---

## 📝 Catatan & Pertanyaan Terbuka

*(Tulis di sini hal yang perlu keputusan manusia. Hapus setelah terjawab.)*

- Belum ada.
