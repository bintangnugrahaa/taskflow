# AGENTS.md — Panduan Utama untuk AI

> Baca file ini **paling pertama**, di setiap sesi baru. Terakhir diperbarui: 2026-12-03.

**TaskFlow** adalah aplikasi manajemen proyek ala Trello (board → list → card) dengan role per-board, komentar, dan notifikasi in-app real-time. Targetnya **simple dan sederhana**. Tulis kode seminimal mungkin yang membuat fitur MVP berjalan.

---

## 1. Wajib Baca (urutan)

| # | File | Baca untuk |
|---|------|------------|
| 1 | `AGENTS.md` | Aturan main (file ini) |
| 2 | `PRD.md` | Apa yang dibuat — dan **apa yang JANGAN dibuat** |
| 3 | `TASKS.md` | Tugas aktif. Kerjakan hanya yang ada di sini |
| 4 | `TECH_STACK.md` | Versi & library yang dikunci, jebakan versi |
| 5 | `ARCHITECTURE.md` | Di mana menaruh file, alur data |

Baca **sesuai kebutuhan tugas**, jangan menebak:

- Menyentuh SQL / model → `DATABASE.md`
- Menambah/mengubah server function atau route → `API.md`
- Menyentuh tampilan UI → `DESIGN.md`

**Jika dokumen saling bertentangan**, prioritasnya: `PRD.md` > `TECH_STACK.md` > `ARCHITECTURE.md` > `DATABASE.md` > `API.md` > `DESIGN.md`. Kode yang bertentangan dengan dokumen = kode yang salah. Jika dokumennya yang keliru, **tanya manusia dulu**, lalu perbarui dokumen di perubahan yang sama.

---

## 2. Aturan Emas

1. **Satu tugas per waktu.** Ambil satu item dari `TASKS.md`, pindahkan ke *Doing*, selesaikan, pindahkan ke *Done*. Maksimal 1 item di *Doing*.
2. **Jangan membuat fitur di luar PRD.** Bagian "JANGAN dibuat dulu" di `PRD.md` bersifat mutlak. Jika ragu, itu berarti tidak.
3. **Jangan menambah dependency** di luar `TECH_STACK.md`. Perlu library baru? Berhenti dan tanya.
4. **Jangan menebak API crate.** Crate-crate di proyek ini versinya baru (lihat `TECH_STACK.md`) dan banyak tutorial online masih untuk versi lama. Sebelum menulis kode yang memakai crate, cek `https://docs.rs/<crate>/<versi>` atau baca source di `~/.cargo/registry/src/`. Kalau tidak bisa memverifikasi, katakan terus terang.
5. **Jangan mengarang nama tabel, kolom, endpoint, atau warna.** Semuanya ada di `DATABASE.md`, `API.md`, `DESIGN.md`. Butuh yang belum ada? Tambahkan ke dokumen **dulu**, baru ke kode.
6. **Pilih yang paling sederhana.** Tidak ada abstraksi (trait, generic, macro, layer tambahan) sebelum ada minimal 3 pemakaian nyata.
7. **Jangan refactor di luar tugas.** Temukan masalah di tempat lain? Catat sebagai item baru di *To Do*, jangan diperbaiki diam-diam.
8. **Perubahan kecil dan bisa diverifikasi.** Satu tugas = satu commit/PR yang lolos semua pemeriksaan di bagian 6.

---

## 3. Cara Menjalankan Project

Prasyarat: Rust sesuai `rust-toolchain.toml` (target `wasm32-unknown-unknown`), Docker + Docker Compose, `cargo-leptos`, `sqlx-cli` (versi di `TECH_STACK.md`).

```bash
# 1. Setup awal (sekali)
cp .env.example .env
docker compose up -d db                 # PostgreSQL saja; app jalan di host

# 2. Development (hot reload, Tailwind ikut ter-build; .env & service db wajib aktif)
LEPTOS_TAILWIND_VERSION=v4.3.5 cargo leptos watch    # http://127.0.0.1:3000

# 3. Database
sqlx migrate add <nama_migrasi>         # buat migrasi baru (forward-only)
sqlx migrate run                        # terapkan migrasi (app juga auto-migrate saat start)
cargo sqlx prepare -- --features ssr    # WAJIB setelah mengubah query!/query_as! → commit folder .sqlx/

# 4. Kualitas kode (jalankan sebelum menyatakan tugas selesai)
cargo fmt --all
cargo clippy --features ssr -- -D warnings
cargo clippy --features hydrate --target wasm32-unknown-unknown -- -D warnings
cargo test --features ssr

# 5. Build produksi / Docker
LEPTOS_TAILWIND_VERSION=v4.3.5 cargo leptos build --release
docker compose up --build              # db + app
```

Catatan: `cargo run` biasa **tidak** dipakai — selalu lewat `cargo leptos` (agar `LEPTOS_OUTPUT_NAME` tertanam dan aset/WASM ter-build). Sejak T-004, server langsung membaca `DATABASE_URL` dan membuka koneksi PostgreSQL saat startup.

---

## 4. Konvensi Kode

- **Bahasa:** kode, nama variabel, komentar, commit dalam **Inggris**. Teks UI yang tampil ke pengguna dalam **Bahasa Indonesia**.
- **Error:** di server pakai `AppError` (`src/server/error.rs`). Dilarang `unwrap()` / `expect()` di jalur request. `expect()` hanya boleh saat startup (config, koneksi DB).
- **Log:** pakai `tracing` (`info!`, `warn!`, `error!`). Dilarang `println!` / `dbg!` di kode yang di-commit. Jangan pernah log password, JWT, atau isi cookie.
- **SQL:** di kode aplikasi (`src/server/repo/`) hanya memakai makro `sqlx::query!` / `query_as!` dengan parameter terikat (`$1`) (di `tests/` boleh memakai `sqlx::query` / `query_scalar` berparameter demi kompatibilitas `SQLX_OFFLINE=true`). Dilarang menyusun SQL dengan `format!`.
- **Kode server-only** (sqlx, argon2, jsonwebtoken, axum) harus di dalam `#[cfg(feature = "ssr")]` atau modul `src/server/`. Kalau tidak, build WASM akan gagal.
- **Penamaan:** `snake_case` fungsi/file, `PascalCase` tipe/komponen Leptos. Satu komponen utama per file.
- **Otorisasi:** setiap server function yang menyentuh data board **wajib** memanggil `authz::require_role(...)` atau `authz::require_action(...)` sebelum query data.
- **Komentar:** jelaskan *mengapa*, bukan *apa*.

---

## 5. Alur Kerja Tiap Tugas

1. Baca item di `TASKS.md` + dokumen yang relevan.
2. Pindahkan item ke **Doing**.
3. Jika perlu mengubah skema/endpoint/warna → ubah `DATABASE.md` / `API.md` / `DESIGN.md` **dulu**.
4. Implementasi seminimal mungkin.
5. Jalankan pemeriksaan di bagian 6.
6. Pindahkan item ke **Done**, tulis satu baris catatan (apa yang berubah, keputusan penting).
7. Jika menemukan pekerjaan lanjutan, tambahkan sebagai item baru di **To Do**. Jangan dikerjakan sekarang.

---

## 6. Definition of Done

Tugas dianggap selesai hanya jika semuanya benar:

- [ ] Sesuai kriteria penerimaan di `TASKS.md` dan tidak melanggar `PRD.md`
- [ ] `cargo fmt --all -- --check` bersih
- [ ] `cargo clippy` (ssr **dan** hydrate/wasm) tanpa warning
- [ ] `cargo test --features ssr` hijau (tulis test untuk logika otorisasi dan repo yang baru)
- [ ] `.sqlx/` ter-update jika ada perubahan query
- [ ] Dokumen terkait ikut diperbarui
- [ ] Tidak ada dependency, file, atau fitur yang tidak diminta

---

## 7. Kapan Harus Berhenti dan Bertanya

- Spesifikasi di dokumen ambigu atau bertentangan.
- Butuh dependency/versi baru, atau API crate tidak bisa diverifikasi.
- Perubahan skema yang menyentuh data yang sudah ada.
- Tugas ternyata jauh lebih besar dari deskripsinya (pecah dulu di `TASKS.md`).
- Ada godaan menambah fitur "sekalian". Jawabannya: tidak.

Bertanyalah dengan singkat: apa masalahnya, 2 opsi, dan rekomendasimu.

---

## 8. Larangan Keras

- Membuat fitur dari daftar "JANGAN dibuat dulu" di `PRD.md`.
- Menyimpan rahasia (`JWT_SECRET`, password DB) di kode atau git. Hanya lewat `.env` (di-`.gitignore`) dan secrets GitHub.
- Menyimpan JWT di `localStorage`. Token hanya di cookie `HttpOnly`.
- Menyimpan password mentah atau memakai hash selain Argon2.
- Mengedit migrasi yang sudah ter-commit. Buat migrasi baru.
- Memakai `unsafe`.
- Menggunakan sintaks Leptos 0.6/0.7, Axum 0.7, atau Tailwind 3 (lihat "Jebakan Versi" di `TECH_STACK.md`).
- Mematikan warning clippy dengan `#[allow(...)]` tanpa alasan tertulis di komentar.
