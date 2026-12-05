# API.md — Daftar Endpoint Backend

> Sumber kebenaran URL, request, dan bentuk respon. **Dilarang mengarang endpoint.** Butuh endpoint baru? Tambahkan di sini dulu. Terakhir diperbarui: 2026-12-03.

## 1. Konvensi

TaskFlow memakai **server function Leptos** sebagai API (tanpa REST terpisah). Tiap fungsi punya URL tetap `/api/<resource>/<action>`.

Cara mendeklarasikan (wajib seragam):

```rust
use leptos::{prelude::*, server_fn::codec::Json};

#[server(prefix = "/api", endpoint = "boards/create", input = Json, output = Json)]
pub async fn create_board(name: String, description: Option<String>) -> Result<BoardSummary, ServerFnError> {
    // body hanya berjalan di server
}
```

> Catatan Leptos 0.8.23 (`server_fn` 0.8.13): atribut `prefix`, `endpoint`, `input = Json`, `output = Json` valid, **tetapi** `Json` tidak diekspor oleh `leptos::prelude::*`. Wajib impor `leptos::server_fn::codec::Json` (tanpa impor ini kompilasi gagal dengan `E0425: cannot find type Json in this scope`).

- **Metode:** `POST` untuk semua endpoint (termasuk yang sifatnya membaca). Request `GET` ke endpoint server function `Json` dibalas `405 Method Not Allowed` (`allow: POST`).
- **URL:** `<prefix>/<endpoint>` persis (mis. `prefix = "/api"`, `endpoint = "ping"` → `/api/ping`, tanpa hash maupun module path).
- **Request body:** objek JSON dengan **nama argumen fungsi** sebagai kunci (mis. `{"name":"TaskFlow"}`; untuk fungsi tanpa argumen kirim `{}`; field hilang menghasilkan `500` dengan body `Deserialization|missing field ...`).
- **Respon sukses:** HTTP `200 OK` (`content-type: application/json`) berisi JSON mentah dari tipe `Ok(T)` (mis. `"pong TaskFlow"`, dan `Result<(), _>` menghasilkan `null`).
- **Auth:** cookie `taskflow_session` (JWT). Endpoint bertanda 🔓 tidak butuh login; selain itu butuh login.
- **Error:** `ServerFnError` dengan pesan `"KODE: pesan"`. Di wire HTTP, `ServerFnError::new("VALIDATION: contoh")` membalas **HTTP `500 Internal Server Error`**, header `serverfnerror: /api/<endpoint>`, `content-type: text/plain`, dan body `ServerError|VALIDATION: contoh` (dideserialisasi di klien menjadi `ServerFnError::ServerError("VALIDATION: contoh")`; catatan: `.to_string()` di klien menambah prefix `"error running server function: "`, jadi cocokkan varian `ServerFnError::ServerError(msg)`). Header yang sudah ditulis lewat `ResponseOptions` tetap terkirim bersama respon error.

| Kode | Arti | Contoh pemicu |
|------|------|----------------|
| `UNAUTHENTICATED` | Belum login / sesi tidak valid | Cookie hilang atau kedaluwarsa |
| `FORBIDDEN` | Login tetapi role tidak cukup | Viewer mencoba membuat card |
| `NOT_FOUND` | Tidak ada **atau** bukan anggota board | ID salah |
| `VALIDATION` | Input melanggar aturan | Judul card kosong |
| `CONFLICT` | Bentrok keadaan | Email sudah terdaftar |
| `INTERNAL` | Kesalahan server (detail hanya di log) | |

> **Terverifikasi di T-004 (2026-12-03):** atribut `#[server(prefix = "/api", endpoint = "...", input = Json, output = Json)]` (dengan impor `Json`), URL final `/api/ping`, `POST` + JSON body argumen, respon `200` JSON mentah, error wire format `500` + `ServerError|...`, serta baca cookie via `leptos_axum::extract::<CookieJar>()` dan tulis `Set-Cookie` via `ResponseOptions::append_header`.
> **Terverifikasi di T-015 (2026-12-03):** fungsi tanpa argumen (`/api/auth/me`, `/api/auth/logout`) menerima request `{}` dan `Result<(), ServerFnError>` (`/api/auth/logout`) membalas `200 OK` JSON `null`.

Semua ID adalah UUID (string). Semua waktu adalah ISO-8601 UTC (`"2026-12-03T08:15:30Z"`). Role: `"owner" | "member" | "viewer"`.

## 2. Tipe Respon (DTO di `src/models/`)

```jsonc
// UserDto            — models/user.rs
{ "id": "uuid", "name": "Ani", "email": "ani@mail.com" }

// UserRef            — pengguna ringkas (tanpa email)
{ "id": "uuid", "name": "Ani" }

// BoardSummary       — models/board.rs
{ "id": "uuid", "name": "Proyek A", "description": "..." /*atau null*/,
  "my_role": "owner", "member_count": 3, "created_at": "..." }

// MemberDto
{ "user_id": "uuid", "name": "Budi", "email": "budi@mail.com", "role": "member" }

// BoardDetail
{ "board": { "id": "uuid", "name": "Proyek A", "description": null },
  "my_role": "member",
  "members": [ MemberDto ],
  "lists": [ { "id": "uuid", "name": "To Do", "position": 1024.0, "cards": [ CardSummary ] } ] }
  // lists urut naik menurut position; cards di dalamnya juga urut naik

// CardSummary        — models/card.rs
{ "id": "uuid", "list_id": "uuid", "title": "Buat login", "position": 1024.0,
  "assignee": UserRef /*atau null*/, "comment_count": 2 }

// CardDetail
{ "id": "uuid", "board_id": "uuid", "list_id": "uuid", "title": "...", "description": "...",
  "position": 1024.0, "assignee": UserRef /*atau null*/, "created_by": UserRef,
  "created_at": "...", "updated_at": "...", "comments": [ CommentDto ] }

// CommentDto         — models/comment.rs (urut lama → baru)
{ "id": "uuid", "card_id": "uuid", "author": UserRef, "body": "...", "created_at": "..." }

// NotificationDto    — models/notification.rs
{ "id": "uuid", "kind": "added_to_board" | "assigned_to_card" | "comment_on_card",
  "actor": UserRef, "board": { "id": "uuid", "name": "Proyek A" },
  "card": { "id": "uuid", "title": "..." } /*null untuk added_to_board*/,
  "is_read": false, "created_at": "..." }
```

Teks notifikasi dibentuk di UI (Bahasa Indonesia), contoh: `"{actor} menambahkanmu ke board {board}"`, `"{actor} menugaskan card {card} kepadamu"`, `"{actor} berkomentar di card {card}"`.

## 3. Endpoint

### 3.1 Auth — `src/api/auth.rs`

| Endpoint | Request | Respon | Catatan |
|----------|---------|--------|---------|
| 🔓 `POST /api/auth/register` | `{ "name", "email", "password" }` | `UserDto` | Set cookie sesi. `CONFLICT` bila email sudah ada |
| 🔓 `POST /api/auth/login` | `{ "email", "password" }` | `UserDto` | Set cookie sesi. Input format/panjang invalid → `VALIDATION`; email tidak ditemukan atau password salah → `UNAUTHENTICATED: Email atau password salah` (selalu generik) |
| `POST /api/auth/logout` | `{}` | `null` | Hapus cookie |
| 🔓 `POST /api/auth/me` | `{}` | `UserDto` atau `null` | `null` bila belum login (bukan error) |

### 3.2 Board — `src/api/boards.rs`

| Endpoint | Request | Respon | Role minimal |
|----------|---------|--------|:------------:|
| `POST /api/boards/list` | `{}` | `[BoardSummary]` | login |
| `POST /api/boards/create` | `{ "name", "description"? }` | `BoardSummary` | login (jadi owner) |
| `POST /api/boards/get` | `{ "board_id" }` | `BoardDetail` | viewer |
| `POST /api/boards/update` | `{ "board_id", "name", "description"? }` | `BoardSummary` | owner |
| `POST /api/boards/delete` | `{ "board_id" }` | `null` | owner |

### 3.3 Anggota — `src/api/members.rs`

| Endpoint | Request | Respon | Role minimal | Catatan |
|----------|---------|--------|:------------:|---------|
| `POST /api/members/add` | `{ "board_id", "email", "role" }` | `MemberDto` | owner | `role` ∈ `member`/`viewer`. Email belum terdaftar → `NOT_FOUND: Pengguna tidak ditemukan`. Sudah anggota → `CONFLICT`. Memicu notifikasi `added_to_board` |
| `POST /api/members/set_role` | `{ "board_id", "user_id", "role" }` | `MemberDto` | owner | `role` ∈ `member`/`viewer`. Tidak bisa mengubah owner |
| `POST /api/members/remove` | `{ "board_id", "user_id" }` | `null` | owner | Tidak bisa mengeluarkan owner |
| `POST /api/members/leave` | `{ "board_id" }` | `null` | member/viewer | Owner → `FORBIDDEN` (hapus board sebagai gantinya) |

### 3.4 List — `src/api/lists.rs`

| Endpoint | Request | Respon | Role minimal |
|----------|---------|--------|:------------:|
| `POST /api/lists/create` | `{ "board_id", "name", "position" }` | `{ id, board_id, name, position }` | member |
| `POST /api/lists/rename` | `{ "list_id", "name" }` | `{ id, board_id, name, position }` | member |
| `POST /api/lists/move` | `{ "list_id", "position" }` | `{ id, board_id, name, position }` | member |
| `POST /api/lists/delete` | `{ "list_id" }` | `null` | owner |

Menghapus list ikut menghapus card dan komentar di dalamnya (cascade).

### 3.5 Card — `src/api/cards.rs`

| Endpoint | Request | Respon | Role minimal | Catatan |
|----------|---------|--------|:------------:|---------|
| `POST /api/cards/create` | `{ "list_id", "title", "position" }` | `CardSummary` | member | |
| `POST /api/cards/get` | `{ "card_id" }` | `CardDetail` | viewer | Termasuk komentar |
| `POST /api/cards/update` | `{ "card_id", "title", "description" }` | `CardDetail` | member | |
| `POST /api/cards/move` | `{ "card_id", "list_id", "position" }` | `CardSummary` | member | `list_id` tujuan harus di board yang sama, kalau tidak `VALIDATION` |
| `POST /api/cards/assign` | `{ "card_id", "assignee_id" }` | `CardSummary` | member | `assignee_id` = `null` untuk melepas. Harus owner/member board. Memicu `assigned_to_card` bila assignee baru ≠ pelaku |
| `POST /api/cards/delete` | `{ "card_id" }` | `null` | member | |

### 3.6 Komentar — `src/api/comments.rs`

| Endpoint | Request | Respon | Role minimal | Catatan |
|----------|---------|--------|:------------:|---------|
| `POST /api/comments/create` | `{ "card_id", "body" }` | `CommentDto` | member | Memicu `comment_on_card` ke assignee + pembuat card (tanpa penulis, tanpa duplikat) |
| `POST /api/comments/delete` | `{ "comment_id" }` | `null` | member | Member hanya komentar sendiri; owner semua; viewer ditolak |

### 3.7 Notifikasi — `src/api/notifications.rs`

| Endpoint | Request | Respon | Catatan |
|----------|---------|--------|---------|
| `POST /api/notifications/list` | `{ "limit"? }` | `[NotificationDto]` | Default 50, maks 50, terbaru dulu |
| `POST /api/notifications/unread_count` | `{}` | `i64` | |
| `POST /api/notifications/mark_read` | `{ "notification_id" }` | `null` | Hanya milik sendiri, selain itu `NOT_FOUND` |
| `POST /api/notifications/mark_all_read` | `{}` | `null` | |

## 4. Route Non-Server-Function

| Route | Metode | Auth | Fungsi |
|-------|--------|------|--------|
| `/healthz` | `GET` | tidak | Balas `200 ok` (untuk Docker/healthcheck) |
| `/ws` | `GET` (upgrade WebSocket) | cookie sesi | Push notifikasi real-time |
| `/*` | `GET` | tergantung halaman | Halaman SSR Leptos + file statis (`/pkg/*`, `/fonts/*`, dst.) |

### WebSocket `/ws`

- **Handshake:** browser mengirim cookie otomatis. Server menolak dengan `401` bila JWT tidak valid dan `403` bila header `Origin` tidak cocok dengan host.
- **Arah:** server → klien saja. Pesan dari klien diabaikan (kecuali `Close`/`Ping` yang ditangani otomatis).
- **Format pesan (teks JSON):**

```json
{ "type": "notification", "data": { /* NotificationDto */ } }
```

- Satu pengguna boleh punya banyak koneksi (beberapa tab); semuanya menerima pesan.
- Klien yang terputus melakukan reconnect dengan backoff (1s, 2s, 4s … maks 30s) dan memuat ulang `notifications/list` setelah tersambung kembali.
- Tidak ada tipe pesan lain di MVP.

## 5. Matriks Otorisasi Ringkas

Implementasi di `src/server/authz.rs` (`require_role`). Urutan hak: `owner` > `member` > `viewer`.

```
viewer  : boards/get, cards/get
member  : + lists/create|rename|move, cards/create|update|move|assign|delete,
            comments/create, comments/delete (milik sendiri), members/leave
owner   : + boards/update|delete, members/add|set_role|remove,
            lists/delete, comments/delete (semua)
login   : boards/list, boards/create, notifications/*
```

## 6. Perubahan API

1. Ubah dokumen ini.
2. Ubah/buat DTO di `src/models/`.
3. Implementasi di `src/api/`.
4. Tambah test otorisasi untuk endpoint baru.
