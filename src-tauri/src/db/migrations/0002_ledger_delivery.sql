-- 0002: 台帳と納品書（Phase 1）
-- 金額はすべて INTEGER（円）。日付は 'YYYY-MM-DD' の TEXT。

-- 商品台帳。コードは文字列（「301-1」がある）。price が NULL なら「単価未設定」
-- shipping_basis: 送料の判定（税抜商品代）に含めるか（送料・加工は含めない）
CREATE TABLE products (
    code           TEXT PRIMARY KEY NOT NULL,
    name           TEXT    NOT NULL,
    unit           TEXT    NOT NULL DEFAULT '',
    price          INTEGER CHECK (price IS NULL OR price >= 0),
    shipping_basis INTEGER NOT NULL DEFAULT 1,
    memo           TEXT    NOT NULL DEFAULT ''
);

-- 別名（同じコードの表記ゆれ・古いコード）。履歴の取り込みで使う
CREATE TABLE product_aliases (
    id         INTEGER PRIMARY KEY,
    alias_code TEXT NOT NULL,
    alias_name TEXT NOT NULL DEFAULT '',
    code       TEXT NOT NULL REFERENCES products (code) ON UPDATE CASCADE ON DELETE CASCADE,
    UNIQUE (alias_code, alias_name)
);

-- 一覧での分類（コードの数字部分の範囲で自動分類。どれにも入らなければ「その他」）
CREATE TABLE product_categories (
    id        INTEGER PRIMARY KEY,
    name      TEXT    NOT NULL,
    code_from INTEGER NOT NULL,
    code_to   INTEGER,              -- NULL は上限なし
    sort      INTEGER NOT NULL
);

INSERT INTO product_categories (name, code_from, code_to, sort) VALUES
    ('紬・縮緬・別紋・紙箱',          105,  126, 1),
    ('塩瀬・ふくさ紙箱',              131,  140, 2),
    ('仕入（既製品）',                201,  211, 3),
    ('縮緬（仕入）',                  301,  310, 4),
    ('祝い着',                        325,  328, 5),
    ('シャンタン・ブロード・桐唐草',  501,  527, 6),
    ('綴',                            602,  615, 7),
    ('送料・加工',                   5001, NULL, 8);

-- 得意先台帳。締め日は得意先ごとに持つ（初期値 20）
-- favorite_order: お得意様ボタンの並び順（NULL はボタンに出さない）
CREATE TABLE customers (
    code           TEXT PRIMARY KEY NOT NULL,
    name           TEXT    NOT NULL,
    kana           TEXT    NOT NULL DEFAULT '',
    dept           TEXT    NOT NULL DEFAULT '',
    person         TEXT    NOT NULL DEFAULT '',
    honorific      TEXT    NOT NULL DEFAULT '様',
    postal         TEXT    NOT NULL DEFAULT '',
    address1       TEXT    NOT NULL DEFAULT '',
    address2       TEXT    NOT NULL DEFAULT '',
    tel            TEXT    NOT NULL DEFAULT '',
    fax            TEXT    NOT NULL DEFAULT '',
    email          TEXT    NOT NULL DEFAULT '',
    closing_day    INTEGER NOT NULL DEFAULT 20 CHECK (closing_day BETWEEN 1 AND 31),
    memo           TEXT    NOT NULL DEFAULT '',
    favorite_order INTEGER
);

CREATE TABLE customer_aliases (
    alias_code TEXT PRIMARY KEY NOT NULL,
    code       TEXT NOT NULL REFERENCES customers (code) ON UPDATE CASCADE ON DELETE CASCADE
);

-- メモ行の定型文（「請求書にてご確認下さい」など）
CREATE TABLE memo_templates (
    id   INTEGER PRIMARY KEY,
    text TEXT    NOT NULL UNIQUE,
    sort INTEGER NOT NULL DEFAULT 0
);

-- 取り込み後の「確認が必要な行」
CREATE TABLE review_items (
    id         INTEGER PRIMARY KEY,
    kind       TEXT NOT NULL CHECK (kind IN ('product', 'customer')),
    ref_code   TEXT NOT NULL,
    message    TEXT NOT NULL,
    resolved   INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

-- 送料の表（適用開始日付き）。伝票の日付で表を選ぶ
CREATE TABLE shipping_tables (
    id             INTEGER PRIMARY KEY,
    effective_from TEXT NOT NULL UNIQUE
);

-- min_amount 円以上なら fee 円（商品 product_code の行を入れる）
CREATE TABLE shipping_tiers (
    table_id     INTEGER NOT NULL REFERENCES shipping_tables (id) ON DELETE CASCADE,
    min_amount   INTEGER NOT NULL CHECK (min_amount >= 0),
    fee          INTEGER NOT NULL CHECK (fee >= 0),
    product_code TEXT    NOT NULL,
    PRIMARY KEY (table_id, min_amount)
);

INSERT INTO shipping_tables (id, effective_from) VALUES (1, '2000-01-01');
INSERT INTO shipping_tiers (table_id, min_amount, fee, product_code) VALUES
    (1,     0, 800, '5003'),
    (1, 30000, 400, '5002'),
    (1, 50000,   0, '5001');

-- 伝票番号の続き。同じ番号は二度と使わない（欠番はあってよい）
CREATE TABLE counters (
    kind   TEXT PRIMARY KEY NOT NULL,
    prefix TEXT    NOT NULL,
    next   INTEGER NOT NULL CHECK (next >= 1),
    width  INTEGER NOT NULL
);

INSERT INTO counters (kind, prefix, next, width) VALUES
    ('delivery', 'N', 852, 5),
    ('estimate', 'M',  46, 5),
    ('invoice',  'S',   1, 5),
    ('payment',  'P',   1, 5);

-- 納品書。得意先名・税率・金額は保存した時点のものを持つ
CREATE TABLE delivery_notes (
    id            INTEGER PRIMARY KEY,
    number        TEXT    NOT NULL UNIQUE,
    customer_code TEXT    NOT NULL,
    customer_name TEXT    NOT NULL,
    honorific     TEXT    NOT NULL,
    date          TEXT    NOT NULL,
    due_date      TEXT,
    tax_rate      INTEGER NOT NULL,
    subtotal      INTEGER NOT NULL,
    tax           INTEGER NOT NULL,
    total         INTEGER NOT NULL,
    invoice_id    INTEGER,             -- 合計請求書に入ったら入る（Phase 2）
    created_at    TEXT    NOT NULL,
    updated_at    TEXT    NOT NULL
);

CREATE INDEX delivery_notes_customer_date ON delivery_notes (customer_code, date);

-- 納品書の行。品名・単位・単価はそのときの台帳からコピーして持つ
-- kind: product（台帳の商品）/ manual（台帳にない商品）/ memo（文字だけ）/ shipping（送料）
CREATE TABLE delivery_lines (
    id             INTEGER PRIMARY KEY,
    note_id        INTEGER NOT NULL REFERENCES delivery_notes (id) ON DELETE CASCADE,
    line_no        INTEGER NOT NULL,
    kind           TEXT    NOT NULL CHECK (kind IN ('product', 'manual', 'memo', 'shipping')),
    product_code   TEXT    NOT NULL DEFAULT '',
    name           TEXT    NOT NULL,
    unit           TEXT    NOT NULL DEFAULT '',
    quantity       INTEGER NOT NULL DEFAULT 0,
    price          INTEGER NOT NULL DEFAULT 0,
    amount         INTEGER NOT NULL DEFAULT 0,
    note           TEXT    NOT NULL DEFAULT '',
    UNIQUE (note_id, line_no)
);

CREATE INDEX delivery_lines_product ON delivery_lines (product_code);
