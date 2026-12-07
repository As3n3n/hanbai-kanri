-- Phase 2：合計請求書（20日締め）・入金・開始残高

-- 合計請求書。kind = opening は「開始残高」（移行時点の未入金額。番号なし・納品書なし）
-- 得意先名と金額は締めた時点のものを持つ。金額は入っている納品書の合計（消費税も各納品書の税額の合計）
CREATE TABLE invoices (
    id            INTEGER PRIMARY KEY,
    kind          TEXT    NOT NULL DEFAULT 'invoice' CHECK (kind IN ('invoice', 'opening')),
    number        TEXT    UNIQUE,      -- 開始残高は NULL
    customer_code TEXT    NOT NULL,
    customer_name TEXT    NOT NULL,
    honorific     TEXT    NOT NULL,
    closing_date  TEXT    NOT NULL,    -- 締め日（開始残高は移行した日）
    period_from   TEXT,                -- 対象期間（前月21日〜当月20日）。開始残高は NULL
    period_to     TEXT,
    subtotal      INTEGER NOT NULL,
    tax           INTEGER NOT NULL,
    total         INTEGER NOT NULL,
    created_at    TEXT    NOT NULL
);

CREATE INDEX invoices_customer ON invoices (customer_code, closing_date);
-- 開始残高は得意先ごとに 1 つ
CREATE UNIQUE INDEX invoices_one_opening ON invoices (customer_code) WHERE kind = 'opening';

CREATE INDEX delivery_notes_invoice ON delivery_notes (invoice_id);

-- 入金。分割払いはないので、合計請求書 1 枚に入金 1 件
-- amount は振り込まれた額、fee は引かれていた振込手数料
CREATE TABLE payments (
    id            INTEGER PRIMARY KEY,
    number        TEXT    NOT NULL UNIQUE,
    invoice_id    INTEGER NOT NULL UNIQUE REFERENCES invoices (id),
    customer_code TEXT    NOT NULL,
    date          TEXT    NOT NULL,
    amount        INTEGER NOT NULL CHECK (amount >= 0),
    fee           INTEGER NOT NULL DEFAULT 0 CHECK (fee >= 0),
    created_at    TEXT    NOT NULL
);
