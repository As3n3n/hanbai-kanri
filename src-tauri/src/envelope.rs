//! 窓つき封筒（長形 3 号・窓 90×45mm）に入れる帳票の宛先。見積書と合計請求書で使う。
//!
//! A4 を三つ折りにして入れると、窓からは紙の「左から 約 17〜107mm・上から 約 10〜54mm」が見える。
//! 紙は封筒の中で動く（右へ最大 25mm ほど、下へ 20mm ほど）ので、宛先は左上に寄せて小さくまとめる。
//! 窓から見える範囲には、宛先のほか（題名・金額など）を置かない。

use crate::delivery::esc;
use crate::ledger::Customer;

/// 帳票の `{{ENVELOPE_CSS}}` に入れる。`.top` は紙の上から 57mm までを占める
pub const CSS: &str = r#"
  /* 位置は紙（.sheet）の端から測る */
  .sheet { position: relative; }
  .top { height: 57mm; flex-shrink: 0; }
  .window { position: absolute; left: 20mm; top: 12mm; width: 84mm; max-height: 42mm; overflow: hidden; font-size: 9pt; line-height: 1.35; }
  .window .to-name { font-size: 14pt; line-height: 1.25; margin-top: 1.5mm; padding-bottom: 0.8mm; border-bottom: 0.3mm solid #000; }
  .window .to-name.long { font-size: 10.5pt; }
  .window .hon { font-size: 11pt; margin-left: 2mm; white-space: nowrap; }
  .window .no { margin-top: 0.8mm; }
  .topright { position: absolute; left: 112mm; right: 14mm; top: 9mm; display: flex; flex-direction: column; align-items: flex-end; gap: 1.5mm; }
  .topright .meta { line-height: 1.4; }
"#;

/// 窓から見える宛先（郵便番号・住所・電話・会社名・部署・お客様番号）
pub fn address(customer: Option<&Customer>, name: &str, honorific: &str) -> String {
    let mut s = String::from(r#"<div class="window">"#);
    if let Some(c) = customer {
        if !c.postal.is_empty() {
            s.push_str(&format!("<div>〒{}</div>", esc(&c.postal)));
        }
        for a in [&c.address1, &c.address2] {
            if !a.is_empty() {
                s.push_str(&format!("<div>{}</div>", esc(a)));
            }
        }
        let telfax: Vec<String> = [("TEL", &c.tel), ("FAX", &c.fax)]
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| format!("{k} {}", esc(v)))
            .collect();
        if !telfax.is_empty() {
            s.push_str(&format!("<div>{}</div>", telfax.join("　")));
        }
    }
    // 長い名前は字を小さくして、窓の中に収める
    let long = if name.chars().count() > 12 {
        " long"
    } else {
        ""
    };
    s.push_str(&format!(
        r#"<div class="to-name{long}">{} <span class="hon">{}</span></div>"#,
        esc(name),
        esc(honorific)
    ));
    if let Some(c) = customer {
        let sub: Vec<&str> = [c.dept.as_str(), c.person.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        if !sub.is_empty() {
            s.push_str(&format!("<div>{}</div>", esc(&sub.join("　"))));
        }
        if !c.code.is_empty() {
            s.push_str(&format!(
                r#"<div class="no">お客様番号 {}</div>"#,
                esc(&c.code)
            ));
        }
    }
    s.push_str("</div>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn customer() -> Customer {
        let conn = crate::billing::tests::setup();
        let code: String = conn
            .query_row("SELECT code FROM customers LIMIT 1", [], |r| r.get(0))
            .unwrap();
        let mut c = crate::ledger::get_customer(&conn, &code).unwrap().unwrap();
        c.postal = "100-0001".into();
        c.address1 = "テスト県ダミー市1-2-3".into();
        c.tel = "000-000-0000".into();
        c.fax = String::new();
        c
    }

    #[test]
    fn address_for_window() {
        let c = customer();
        let html = address(Some(&c), "ダミー<商店>", "御中");
        for s in [
            "〒100-0001",
            "テスト県ダミー市1-2-3",
            "TEL 000-000-0000",
            "ダミー&lt;商店&gt;",
            "御中",
        ] {
            assert!(html.contains(s), "{s}");
        }
        assert!(html.contains(&format!("お客様番号 {}", c.code)));
        assert!(!html.contains("FAX"));
        assert!(!html.contains("long"));

        // 台帳にない名前は、名前だけを出す
        let html = address(None, "とても長い名前のダミー呉服店本店", "様");
        assert!(html.contains("to-name long"));
        assert!(!html.contains("〒") && !html.contains("お客様番号"));
    }
}
