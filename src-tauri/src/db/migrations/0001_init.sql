-- 0001: 土台（Phase 0）
-- 金額はすべて INTEGER（円）。日付は 'YYYY-MM-DD' の TEXT。

-- 設定（キーと値）。自社情報・拡大率・プリンタ名・管理者パスワードのハッシュなど
CREATE TABLE settings (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

-- 消費税率（将来の税率変更に備え、適用開始日付きで持つ）
-- rate_percent は整数のパーセント（10 = 10%）
CREATE TABLE tax_rates (
    id             INTEGER PRIMARY KEY,
    effective_from TEXT    NOT NULL UNIQUE,
    rate_percent   INTEGER NOT NULL CHECK (rate_percent >= 0 AND rate_percent <= 100)
);

INSERT INTO tax_rates (effective_from, rate_percent) VALUES ('2019-10-01', 10);
