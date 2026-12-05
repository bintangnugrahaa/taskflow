# DATABASE.md — Skema PostgreSQL

> Sumber kebenaran nama tabel dan kolom. **Dilarang mengarang** tabel/kolom di luar dokumen ini. Mau menambah? Ubah dokumen ini + buat migrasi baru dulu. Terakhir diperbarui: 2026-12-03.

## 1. Konvensi

- PostgreSQL 17. Nama tabel **jamak**, `snake_case`. Kolom `snake_case`.
- Primary key: `id UUID PRIMARY KEY DEFAULT gen_random_uuid()` (dibuat oleh DB; Rust tidak membuat UUID).
- Waktu: `TIMESTAMPTZ NOT NULL DEFAULT now()` → `chrono::DateTime<Utc>`. Kolom `updated_at` diisi manual (`updated_at = now()`) di query `UPDATE`; **tanpa trigger**.
- Enum disimpan sebagai `TEXT` + `CHECK` (bukan tipe enum Postgres) agar pemetaan Rust sederhana.
- Email selalu disimpan **huruf kecil**; aplikasi menormalisasi sebelum menyimpan.
- Hapus = hapus permanen (tanpa soft delete). Relasi memakai `ON DELETE CASCADE` kecuali dinyatakan lain.
- Migrasi **forward-only** di `migrations/`. Jangan edit migrasi yang sudah ter-commit.
- Query aplikasi (`src/server/repo/`) hanya memakai makro `sqlx::query!` / `query_as!`. Setelah mengubah query: `cargo sqlx prepare -- --features ssr`. (Test di `tests/` boleh memakai `sqlx::query` / `query_scalar` berparameter agar tetap kompatibel dengan `SQLX_OFFLINE=true`.)

## 2. Diagram Relasi

```
users ─┬──< board_members >──┬─ boards
       │      (role)         │
       │                     ├──< lists ──< cards ──< comments
       │                     │               │  └─ assignee_id → users
       │                     │               └─ created_by    → users
       ├──< comments (author_id)
       └──< notifications (user_id = penerima, actor_id = pelaku)
                 └─ board_id → boards,  card_id → cards (nullable)
```

## 3. Migrasi `migrations/0001_init.sql`

```sql
-- USERS ---------------------------------------------------------------
CREATE TABLE users (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email         TEXT        NOT NULL UNIQUE,
    name          TEXT        NOT NULL,
    password_hash TEXT        NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_email_lowercase CHECK (email = lower(email)),
    CONSTRAINT users_email_len       CHECK (char_length(email) BETWEEN 3 AND 254),
    CONSTRAINT users_name_len        CHECK (char_length(name) BETWEEN 1 AND 50)
);

-- BOARDS --------------------------------------------------------------
CREATE TABLE boards (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT        NOT NULL,
    description TEXT,
    created_by  UUID        NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT boards_name_len CHECK (char_length(name) BETWEEN 1 AND 60),
    CONSTRAINT boards_desc_len CHECK (description IS NULL OR char_length(description) <= 500)
);

-- BOARD MEMBERS (role per-board) -------------------------------------
CREATE TABLE board_members (
    board_id   UUID        NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    user_id    UUID        NOT NULL REFERENCES users(id)  ON DELETE CASCADE,
    role       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (board_id, user_id),
    CONSTRAINT board_members_role CHECK (role IN ('owner', 'member', 'viewer'))
);
-- Tepat satu owner per board
CREATE UNIQUE INDEX board_members_one_owner ON board_members (board_id) WHERE role = 'owner';
CREATE INDEX board_members_user_idx ON board_members (user_id);

-- LISTS ---------------------------------------------------------------
CREATE TABLE lists (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    board_id   UUID             NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    name       TEXT             NOT NULL,
    position   DOUBLE PRECISION NOT NULL,
    created_at TIMESTAMPTZ      NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ      NOT NULL DEFAULT now(),
    CONSTRAINT lists_name_len CHECK (char_length(name) BETWEEN 1 AND 50),
    CONSTRAINT lists_id_board_key UNIQUE (id, board_id)   -- target FK komposit dari cards
);
CREATE INDEX lists_board_pos_idx ON lists (board_id, position);

-- CARDS ---------------------------------------------------------------
CREATE TABLE cards (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    board_id    UUID             NOT NULL,
    list_id     UUID             NOT NULL,
    title       TEXT             NOT NULL,
    description TEXT             NOT NULL DEFAULT '',
    position    DOUBLE PRECISION NOT NULL,
    assignee_id UUID REFERENCES users(id) ON DELETE SET NULL,
    created_by  UUID             NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    created_at  TIMESTAMPTZ      NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ      NOT NULL DEFAULT now(),
    -- card selalu satu board dengan list-nya (juga saat dipindah)
    CONSTRAINT cards_list_board_fk FOREIGN KEY (list_id, board_id)
        REFERENCES lists (id, board_id) ON DELETE CASCADE,
    CONSTRAINT cards_board_fk FOREIGN KEY (board_id) REFERENCES boards(id) ON DELETE CASCADE,
    CONSTRAINT cards_title_len CHECK (char_length(title) BETWEEN 1 AND 120),
    CONSTRAINT cards_desc_len  CHECK (char_length(description) <= 5000)
);
CREATE INDEX cards_list_pos_idx ON cards (list_id, position);
CREATE INDEX cards_board_idx    ON cards (board_id);
CREATE INDEX cards_assignee_idx ON cards (assignee_id);

-- COMMENTS ------------------------------------------------------------
CREATE TABLE comments (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    card_id    UUID        NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    author_id  UUID        NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    body       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT comments_body_len CHECK (char_length(body) BETWEEN 1 AND 2000)
);
CREATE INDEX comments_card_idx ON comments (card_id, created_at);

-- NOTIFICATIONS -------------------------------------------------------
CREATE TABLE notifications (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    UUID        NOT NULL REFERENCES users(id)  ON DELETE CASCADE,  -- penerima
    actor_id   UUID        NOT NULL REFERENCES users(id)  ON DELETE CASCADE,  -- pelaku
    kind       TEXT        NOT NULL,
    board_id   UUID        NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    card_id    UUID                 REFERENCES cards(id)  ON DELETE CASCADE,
    is_read    BOOLEAN     NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT notifications_kind CHECK (kind IN ('added_to_board', 'assigned_to_card', 'comment_on_card')),
    -- kind yang berkaitan dengan card wajib punya card_id
    CONSTRAINT notifications_card_required CHECK (kind = 'added_to_board' OR card_id IS NOT NULL)
);
CREATE INDEX notifications_user_idx ON notifications (user_id, created_at DESC);
CREATE INDEX notifications_unread_idx ON notifications (user_id) WHERE is_read = false;
```

## 4. Kamus Tabel Singkat

| Tabel | Kolom | Catatan |
|-------|-------|---------|
| `users` | `id, email, name, password_hash, created_at, updated_at` | `password_hash` **tidak pernah** masuk DTO |
| `boards` | `id, name, description, created_by, created_at, updated_at` | Owner ditentukan oleh `board_members.role = 'owner'` |
| `board_members` | `board_id, user_id, role, created_at` | PK komposit. `role` ∈ `owner`/`member`/`viewer` |
| `lists` | `id, board_id, name, position, created_at, updated_at` | Urut naik menurut `position` |
| `cards` | `id, board_id, list_id, title, description, position, assignee_id, created_by, created_at, updated_at` | `board_id` didenormalisasi untuk otorisasi cepat; FK komposit menjaga konsistensi |
| `comments` | `id, card_id, author_id, body, created_at` | Tanpa `updated_at` (tidak ada edit) |
| `notifications` | `id, user_id, actor_id, kind, board_id, card_id, is_read, created_at` | `kind` ∈ `added_to_board`/`assigned_to_card`/`comment_on_card` |

## 5. Aturan yang Ditegakkan di Aplikasi (bukan oleh DB)

| Aturan | Ditegakkan di |
|--------|---------------|
| Saat board dibuat, insert `boards` + `board_members(role='owner')` dalam **satu transaksi** | `repo::boards::create` |
| `assignee_id` harus anggota board dengan role `owner`/`member` (bukan `viewer`) | `api::cards::assign_card` |
| Role `owner` tidak bisa diberikan, diubah, atau dikeluarkan lewat endpoint anggota | `api::members::*` |
| Viewer yang di-downgrade/dikeluarkan: assignee card-nya di-reset ke `NULL` bila role baru `viewer` atau dikeluarkan (`UPDATE cards SET assignee_id = NULL ...` dalam transaksi yang sama) | `api::members::*` |
| Posisi harus bilangan hingga (bukan NaN/∞) | `api::lists::*`, `api::cards::*` |
| Email dinormalisasi `lower(trim(email))` sebelum insert/cari | `repo::users` |

## 6. Query yang Sering Dibutuhkan (acuan, bukan kode final)

```sql
-- Role pengguna di board (dasar semua otorisasi)
SELECT role FROM board_members WHERE board_id = $1 AND user_id = $2;

-- Board milik pengguna
SELECT b.id, b.name, b.description, b.created_at, bm.role,
       (SELECT count(*) FROM board_members WHERE board_id = b.id) AS member_count
FROM boards b JOIN board_members bm ON bm.board_id = b.id
WHERE bm.user_id = $1
ORDER BY b.created_at DESC;

-- Board dari sebuah card
SELECT board_id FROM cards WHERE id = $1;

-- Notifikasi terbaru + data tampilan
SELECT n.id, n.kind, n.is_read, n.created_at,
       n.actor_id, u.name AS actor_name,
       n.board_id, b.name AS board_name,
       n.card_id, c.title AS card_title
FROM notifications n
JOIN users  u ON u.id = n.actor_id
JOIN boards b ON b.id = n.board_id
LEFT JOIN cards c ON c.id = n.card_id
WHERE n.user_id = $1
ORDER BY n.created_at DESC
LIMIT $2;
```

## 7. Seed Data

Tidak ada seed di produksi. Untuk development boleh ada `scripts/seed.sql` (di luar `migrations/`) berisi 2 pengguna dan 1 board contoh; hash password dibuat lewat aplikasi, jangan ditulis manual.
