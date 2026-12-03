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
