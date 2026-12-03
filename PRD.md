# PRD.md — TaskFlow (MVP)

> Nyawa aplikasi. Terakhir diperbarui: 2026-12-03.

## 1. Ringkasan

**TaskFlow** adalah manajemen proyek ala Trello yang simple: pengguna membuat **board**, board berisi **list** (kolom), list berisi **card** (tugas). Anggota board punya **role** (Owner / Member / Viewer), bisa saling **berkomentar** di card, dan menerima **notifikasi in-app real-time**.

**Prinsip produk:** sederhana, cepat dipakai, tanpa fitur yang tidak perlu. Satu orang bisa menyelesaikan MVP ini.

**Pengguna:** tim kecil (2–10 orang) yang butuh papan tugas bersama tanpa kerumitan.

**Bahasa UI:** Bahasa Indonesia. **Platform:** web desktop (responsif dasar, tidak dioptimalkan untuk touch).

---

## 2. Fitur MVP (BOLEH dibuat)

### F1. Autentikasi
- Daftar (nama, email, password), masuk, keluar.
- Sesi lewat cookie `HttpOnly` berisi JWT. Tanpa refresh token.
- Halaman board hanya bisa diakses jika sudah masuk; jika belum, arahkan ke `/login`.

### F2. Board
- Buat board (nama wajib, deskripsi opsional). Pembuatnya otomatis menjadi **Owner**.
- Daftar "Board saya": semua board tempat pengguna menjadi anggota.
- Ubah nama/deskripsi board dan hapus board (Owner saja).

### F3. Anggota & Role (per-board)
- Owner menambah anggota dengan **email** (pengguna harus sudah terdaftar), menentukan role, mengubah role, dan mengeluarkan anggota.
- Member dan Viewer bisa keluar dari board sendiri.
- Tiap board punya tepat **satu Owner** (pembuatnya). Tidak ada transfer kepemilikan.

| Aksi | Owner | Member | Viewer |
|------|:-----:|:------:|:------:|
| Melihat board, list, card, komentar | ✅ | ✅ | ✅ |
| Ubah nama/deskripsi board, hapus board | ✅ | ❌ | ❌ |
| Kelola anggota (tambah, ubah role, keluarkan) | ✅ | ❌ | ❌ |
| Buat, ganti nama, urutkan list | ✅ | ✅ | ❌ |
| Hapus list | ✅ | ❌ | ❌ |
| Buat, edit, pindah, hapus card | ✅ | ✅ | ❌ |
| Menugaskan (assign) card | ✅ | ✅ | ❌ |
| Menulis komentar | ✅ | ✅ | ❌ |
| Hapus komentar | semua | milik sendiri | ❌ |
| Keluar dari board | ❌ | ✅ | ✅ |

### F4. List & Card
- Buat, ganti nama, hapus list. Urutan list bisa diubah.
- Buat card (judul wajib, deskripsi teks biasa opsional), edit, hapus.
- **Pindah card** antar list dan ubah urutan dengan drag-and-drop bawaan browser (HTML5 DnD).
- Satu card bisa ditugaskan ke **satu** anggota (Owner/Member; Viewer tidak bisa jadi assignee).

### F5. Komentar
- Anggota (Owner/Member) menulis komentar teks biasa di card. Komentar diurutkan lama → baru.
- Hapus komentar sesuai tabel role. Tidak ada edit komentar.

### F6. Notifikasi in-app real-time
Dikirim lewat WebSocket (`axum::extract::ws`) saat pengguna sedang online, dan **selalu disimpan** di database agar tetap terlihat saat login berikutnya.

| Kejadian | Penerima |
|----------|----------|
| Ditambahkan ke board | Pengguna yang ditambahkan |
| Card ditugaskan kepadamu | Assignee baru (bukan dirinya sendiri) |
| Komentar baru di card | Assignee dan pembuat card, kecuali penulis komentar |

- Ikon lonceng di navbar dengan badge jumlah belum dibaca.
- Dropdown daftar notifikasi (50 terbaru), klik untuk menandai dibaca dan membuka board terkait, tombol "Tandai semua dibaca".

---

## 3. JANGAN DIBUAT DULU (Cegah Over-Engineering)

Daftar ini **mutlak**. Fitur di bawah **tidak boleh** dibuat, tidak boleh "disiapkan dulu", dan tidak boleh dibuatkan tabel/kolom/endpoint-nya. Menambah satu item dari daftar ini hanya boleh lewat perubahan eksplisit di `PRD.md` oleh manusia.

### Fitur produk
- ❌ Label/tag, checklist, due date/reminder, lampiran file/upload gambar, cover card, estimasi/poin
- ❌ Edit komentar, reply/thread komentar, @mention, reaksi emoji, rich text/Markdown editor
- ❌ Multi-assignee, watcher/subscribe card, aktivitas/audit log, riwayat perubahan card
- ❌ Archive/restore (board, list, card), trash, undo/redo
- ❌ Template board, duplikasi board/card, pindah card antar board
- ❌ Pencarian, filter, sorting kustom, tampilan lain (kalender, timeline, tabel)
- ❌ Workspace/organisasi/tim, board publik, link undangan/invite token
- ❌ Transfer kepemilikan board, role kustom, permission per-card
- ❌ Dashboard/statistik/laporan, ekspor/impor data, integrasi pihak ketiga, webhook
- ❌ Dark mode, tema kustom, multi-bahasa (i18n), PWA/offline, aplikasi mobile
- ❌ Drag-and-drop untuk perangkat sentuh, shortcut keyboard

### Akun & keamanan
- ❌ Login sosial (OAuth/Google/GitHub), 2FA, magic link
- ❌ Verifikasi email, lupa/reset password, ubah password/profil/avatar, hapus akun
- ❌ Refresh token, manajemen sesi/perangkat, rate limiting, CAPTCHA
- ❌ Role global/admin/panel admin

### Notifikasi
- ❌ **Email apa pun** (library `lettre` dikunci di stack tetapi **tidak dipakai** di MVP), push notification browser, SMS
- ❌ Pengaturan preferensi notifikasi, digest, snooze
- ❌ Sinkronisasi board real-time (kartu bergerak live antar pengguna). WebSocket **hanya** untuk notifikasi
- ❌ Indikator "sedang online"/"sedang mengetik"

### Teknis
- ❌ Microservice, message queue (Redis/NATS/Kafka), cache layer, background job/worker
- ❌ Skala horizontal (WebSocket hub cukup in-memory, satu instance)
- ❌ GraphQL, REST API publik terpisah, dokumentasi OpenAPI/Swagger, API key
- ❌ Paginasi/infinite scroll (kecuali batas 50 pada notifikasi), full-text search, soft delete
- ❌ Internasionalisasi, feature flag, plugin system, event sourcing, CQRS
- ❌ Abstraksi "untuk nanti": repository trait generik, dependency injection framework, macro kustom
- ❌ Library UI/komponen eksternal (shadcn, daisyUI, dsb.) dan library drag-and-drop
- ❌ Kubernetes, Terraform, monitoring stack (Prometheus/Grafana), CD otomatis ke server

---

## 4. Alur Utama Pengguna

1. **Daftar → masuk** → landing di `/boards`.
2. **Buat board** → otomatis Owner → masuk ke `/boards/:id`.
3. **Tambah list** ("To Do", "Doing", "Done") → **tambah card** → **seret card** antar list.
4. **Owner menambah anggota** via email → anggota baru menerima notifikasi real-time → board muncul di daftar mereka.
5. **Buka card** → tulis deskripsi, tugaskan ke anggota, tulis komentar → penerima mendapat notifikasi.
6. **Lonceng notifikasi** → klik → loncat ke board terkait.

## 5. Halaman (Route UI)

| Route | Halaman | Akses |
|-------|---------|-------|
| `/login` | Masuk | Publik |
| `/register` | Daftar | Publik |
| `/boards` | Daftar board saya + tombol buat board | Login |
| `/boards/:id` | Papan (list, card). Card dibuka sebagai modal. Panel anggota sebagai modal | Anggota board |
| `*` | 404 | Publik |

`/` mengarahkan ke `/boards` (jika login) atau `/login`.

## 6. Aturan Validasi

| Field | Aturan |
|-------|--------|
| Nama pengguna | 1–50 karakter |
| Email | format valid, maks 254, disimpan huruf kecil, unik |
| Password | 8–128 karakter |
| Nama board | 1–60 |
| Deskripsi board | maks 500 |
| Nama list | 1–50 |
| Judul card | 1–120 |
| Deskripsi card | maks 5000 |
| Komentar | 1–2000 |

## 7. Non-Fungsional (secukupnya)

- Password di-hash dengan **Argon2**; JWT **HS256**, berlaku 7 hari, disimpan di cookie `HttpOnly; SameSite=Lax` (`Secure` di produksi).
- Halaman utama termuat < 2 detik di jaringan normal; interaksi drag-and-drop terasa instan.
- Server tidak boleh panik karena input pengguna.
- Satu instance server dan satu database PostgreSQL sudah cukup.

## 8. Definisi "MVP Selesai"

- Semua fitur F1–F6 berjalan sesuai tabel role.
- Dua pengguna di dua browser: A menambah B ke board → B melihat notifikasi **tanpa refresh**.
- CI hijau (fmt, clippy, test, build) dan `docker compose up --build` menjalankan aplikasi utuh.
