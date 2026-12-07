-- Phase 3：見積書（売上・請求には入れない）
-- 得意先は台帳から選ぶか、名前を手で書く（そのときは customer_code = ''）
CREATE TABLE estimates (
    id            INTEGER PRIMARY KEY,
    number        TEXT    NOT NULL UNIQUE,
    customer_code TEXT    NOT NULL DEFAULT '',
    customer_name TEXT    NOT NULL,
    honorific     TEXT    NOT NULL,
    date          TEXT    NOT NULL,
    due_date      TEXT,                -- 納品期日
    valid_until   TEXT,                -- 有効期限
    note          TEXT    NOT NULL DEFAULT '',  -- 備考
    tax_rate      INTEGER NOT NULL,
    subtotal      INTEGER NOT NULL,
    tax           INTEGER NOT NULL,
    total         INTEGER NOT NULL,
    created_at    TEXT    NOT NULL,
    updated_at    TEXT    NOT NULL
);

CREATE INDEX estimates_customer_date ON estimates (customer_code, date);

CREATE TABLE estimate_lines (
    id           INTEGER PRIMARY KEY,
    estimate_id  INTEGER NOT NULL REFERENCES estimates (id) ON DELETE CASCADE,
    line_no      INTEGER NOT NULL,
    kind         TEXT    NOT NULL CHECK (kind IN ('product', 'manual', 'memo', 'shipping')),
    product_code TEXT    NOT NULL DEFAULT '',
    name         TEXT    NOT NULL,
    unit         TEXT    NOT NULL DEFAULT '',
    quantity     INTEGER NOT NULL DEFAULT 0,
    price        INTEGER NOT NULL DEFAULT 0,
    amount       INTEGER NOT NULL DEFAULT 0,
    note         TEXT    NOT NULL DEFAULT '',
    UNIQUE (estimate_id, line_no)
);

CREATE INDEX delivery_notes_date ON delivery_notes (date);
