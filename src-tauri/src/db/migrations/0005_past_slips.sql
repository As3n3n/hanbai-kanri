-- Phase 4：販売らくだの過去の伝票

-- imported: 取り込んだ納品書。settled: 移行前に締め済み（請求・未入金の計算に入れない。直せない）
ALTER TABLE delivery_notes ADD COLUMN imported INTEGER NOT NULL DEFAULT 0;
ALTER TABLE delivery_notes ADD COLUMN settled  INTEGER NOT NULL DEFAULT 0;
ALTER TABLE delivery_notes ADD COLUMN past_invoice_id INTEGER;

CREATE INDEX delivery_notes_past_invoice ON delivery_notes (past_invoice_id);

-- 過去の合計請求書。見るだけ（未入金には出さない）。番号は販売らくだのまま（重なることがある）
CREATE TABLE past_invoices (
    id            INTEGER PRIMARY KEY,
    number        TEXT    NOT NULL,
    customer_code TEXT    NOT NULL,
    customer_name TEXT    NOT NULL,
    closing_date  TEXT    NOT NULL,
    prev_billed   INTEGER NOT NULL,   -- 前回御請求額
    received      INTEGER NOT NULL,   -- 御入金額
    fee           INTEGER NOT NULL,   -- 手数料額
    carryover     INTEGER NOT NULL,   -- 繰越金額
    subtotal      INTEGER NOT NULL,
    tax           INTEGER NOT NULL,
    total         INTEGER NOT NULL,   -- 今回の売上（税込）
    billed        INTEGER NOT NULL    -- 今回御請求額（繰越をふくむ）
);
CREATE INDEX past_invoices_customer ON past_invoices (customer_code, closing_date);

-- 過去の入金。見るだけ。amount は受け取った額、fee は振込手数料、method は「振込」など
CREATE TABLE past_payments (
    id            INTEGER PRIMARY KEY,
    number        TEXT    NOT NULL,
    customer_code TEXT    NOT NULL,
    customer_name TEXT    NOT NULL,
    date          TEXT    NOT NULL,
    amount        INTEGER NOT NULL,
    fee           INTEGER NOT NULL,
    method        TEXT    NOT NULL
);
CREATE INDEX past_payments_customer ON past_payments (customer_code, date);
