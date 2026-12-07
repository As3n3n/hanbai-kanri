//! 管理者メニューのパスワード（argon2 でハッシュ化して settings に保存）。

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use rusqlite::Connection;

use crate::settings;

pub const MIN_LEN: usize = 4;

pub fn is_password_set(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(settings::get(conn, settings::ADMIN_PASSWORD_HASH)?.is_some())
}

pub fn set_password(conn: &Connection, password: &str) -> Result<(), String> {
    if password.chars().count() < MIN_LEN {
        return Err(format!("パスワードは{MIN_LEN}文字以上にしてください"));
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| e.to_string())?
        .to_string();
    settings::set(conn, settings::ADMIN_PASSWORD_HASH, &hash).map_err(|e| e.to_string())
}

pub fn verify(conn: &Connection, password: &str) -> Result<bool, String> {
    let Some(stored) =
        settings::get(conn, settings::ADMIN_PASSWORD_HASH).map_err(|e| e.to_string())?
    else {
        return Ok(false);
    };
    let parsed = PasswordHash::new(&stored).map_err(|e| e.to_string())?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_verify() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        crate::db::migrate(&mut conn).unwrap();
        assert!(!is_password_set(&conn).unwrap());
        assert!(!verify(&conn, "anything").unwrap());
        assert!(set_password(&conn, "abc").is_err());
        set_password(&conn, "まごのパス").unwrap();
        assert!(is_password_set(&conn).unwrap());
        assert!(verify(&conn, "まごのパス").unwrap());
        assert!(!verify(&conn, "ちがう").unwrap());
    }
}
