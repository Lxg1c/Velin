//! Explicitly selected, UTF-8 CSV exports only. Passwords and notes stay in Rust
//! between preview and confirmation. No browser profiles or keychains are read.
use crate::{
    model::{Field, Vault},
    Result,
};
use csv::{ReaderBuilder, StringRecord};
use serde_json::{json, Value};
use std::collections::HashSet;
use url::Url;

const HEADER_ERROR: &str = "Нужен CSV с заголовками «Пароль» и «URL» или «Название».";
const CHANGED: &str = "Список изменился или содержит дубликаты. Повторите импорт.";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Column {
    Name,
    Url,
    Login,
    Password,
    Notes,
    Otp,
}

fn column(header: &str) -> Option<Column> {
    let normalized = header.trim().to_lowercase().replace([' ', '_', '-'], "");
    match normalized.as_str() {
        "name" | "title" | "service" | "имя" | "название" | "сервис" => {
            Some(Column::Name)
        }
        "url" | "origin" | "website" | "site" | "loginuri" | "сайт" | "адрес" | "вебсайт" => {
            Some(Column::Url)
        }
        "username"
        | "login"
        | "user"
        | "email"
        | "loginusername"
        | "логин"
        | "имяпользователя"
        | "почта" => Some(Column::Login),
        "password" | "loginpassword" | "пароль" => Some(Column::Password),
        "note" | "notes" | "comment" | "заметка" | "заметки" | "примечание" => {
            Some(Column::Notes)
        }
        "otpauth" | "totp" | "logintotp" => Some(Column::Otp),
        _ => None,
    }
}

fn headers(record: &StringRecord) -> Option<Vec<(Column, usize)>> {
    let mut seen = HashSet::new();
    let mut columns = Vec::new();
    for (index, label) in record.iter().enumerate() {
        if let Some(key) = column(label) {
            if !seen.insert(key) {
                return None;
            } // Ambiguous columns can expose a secret in preview.
            columns.push((key, index));
        }
    }
    (seen.contains(&Column::Password)
        && (seen.contains(&Column::Name) || seen.contains(&Column::Url)))
    .then_some(columns)
}

fn host(raw: &str) -> String {
    let parsed = Url::parse(raw.trim()).or_else(|_| Url::parse(&format!("https://{}", raw.trim())));
    parsed
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}

struct Row {
    name: String,
    fields: Vec<Field>,
}

fn row(record: &StringRecord, columns: &[(Column, usize)]) -> Option<Row> {
    let read = |key| {
        columns
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, i)| record.get(*i))
            .unwrap_or_default()
    };
    let mut name = read(Column::Name).trim().to_owned();
    if name.is_empty() {
        name = host(read(Column::Url));
    }
    if name.is_empty()
        || name.chars().count() > 128
        || name.chars().any(char::is_control)
        || read(Column::Password).is_empty()
    {
        return None;
    }
    let mut fields = Vec::new();
    for (key, label, secret) in [
        (Column::Login, "Логин", false),
        (Column::Password, "Пароль", true),
        (Column::Url, "URL", false),
        (Column::Notes, "Заметки", true),
        (Column::Otp, "OTPAuth", true),
    ] {
        let value = read(key);
        if value.contains('\0') || value.chars().count() > 8192 {
            return None;
        }
        if !value.is_empty() {
            fields.push(Field {
                label: label.into(),
                value: value.to_owned(),
                secret,
            });
        }
    }
    Some(Row { name, fields })
}

// Use borrowed slices while matching, so the duplicate index holds no password
// copies. Never merge accounts that merely share a host or a login.
#[derive(PartialEq, Eq, Hash)]
struct Identity<'a> {
    name: &'a str,
    url: &'a str,
    login: &'a str,
    password: &'a str,
    notes: &'a str,
    otp: &'a str,
}

fn identity<'a>(name: &'a str, fields: &'a [Field]) -> Identity<'a> {
    let mut key = Identity {
        name,
        url: "",
        login: "",
        password: "",
        notes: "",
        otp: "",
    };
    for field in fields {
        match column(&field.label) {
            Some(Column::Login) => key.login = &field.value,
            Some(Column::Url) => key.url = &field.value,
            Some(Column::Password) => key.password = &field.value,
            Some(Column::Notes) => key.notes = &field.value,
            Some(Column::Otp) => key.otp = &field.value,
            _ => (),
        }
    }
    key
}

pub struct Import(Vec<Row>);

pub fn parse(text: &str, vault: &Vault) -> Result<(Import, Value)> {
    if text.len() > 4 * 1024 * 1024 {
        return Err("Размер CSV больше 4 МБ.".into());
    }
    let bytes = text.trim_start_matches('\u{feff}').as_bytes();
    let (mut reader, columns) = (*b",;\t")
        .into_iter()
        .find_map(|separator| {
            let mut reader = ReaderBuilder::new().delimiter(separator).from_reader(bytes);
            let columns = headers(reader.headers().ok()?)?;
            Some((reader, columns))
        })
        .ok_or(HEADER_ERROR)?;

    let mut rows = Vec::new();
    let mut skipped = 0;
    for (index, record) in reader.records().enumerate() {
        if index >= 5000 {
            return Err("Импортируйте не более 5000 строк за раз.".into());
        }
        match record.ok().and_then(|record| row(&record, &columns)) {
            Some(row) => rows.push(row),
            None => skipped += 1,
        }
    }
    let mut seen: HashSet<_> = vault
        .records()
        .map(|(name, fields)| identity(name, fields))
        .collect();
    let mut preview = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let key = identity(&row.name, &row.fields);
        let login = key.login;
        // A URL may contain user info, a reset token or a private query string.
        // Keep the full URL in the encrypted record; preview only the host.
        let url = host(key.url);
        let duplicate = !seen.insert(key);
        preview.push(json!({"index":index, "name":row.name, "login":login, "url":url, "duplicate":duplicate}));
    }
    Ok((Import(rows), json!({"rows":preview, "skipped":skipped})))
}

impl Import {
    pub fn apply(&self, indices: &[usize], vault: &mut Vault) -> Result<()> {
        if indices.is_empty() || indices.len() > self.0.len() {
            return Err("Выберите записи для импорта.".into());
        }
        let mut seen: HashSet<_> = vault
            .records()
            .map(|(name, fields)| identity(name, fields))
            .collect();
        let mut next = vault.clone();
        for &index in indices {
            let row = self.0.get(index).ok_or(CHANGED)?;
            if !seen.insert(identity(&row.name, &row.fields)) {
                return Err(CHANGED.into());
            }
            next.save(None, None, &row.name, row.fields.clone())?;
        }
        *vault = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_escaped_fields_are_preserved_but_hidden() {
        let mut vault = Vault::default();
        let csv = "\u{feff}name,url,username,password,note\r\nSteam,https://example.org/a?token=hidden,me,\" p,\"\"q \",\"line1\nline2\"";
        let (import, preview) = parse(csv, &vault).unwrap();
        assert_eq!(
            preview,
            json!({"rows":[{"index":0,"name":"Steam","login":"me","url":"example.org","duplicate":false}],"skipped":0})
        );
        import.apply(&[0], &mut vault).unwrap();
        let (_, fields) = vault.records().next().unwrap();
        assert_eq!(fields[1].value, " p,\"q ");
        assert_eq!(fields[3].value, "line1\nline2");
        assert!(fields[1].secret && fields[3].secret);
    }

    #[test]
    fn firefox_semicolon_and_safari() {
        let v = Vault::default();
        let (_, view) = parse(
            "url,username,password,httpRealm\nhttps://host.example/path,x,y,",
            &v,
        )
        .unwrap();
        assert_eq!(view["rows"][0]["name"], "host.example");
        let (_, view) = parse(
            "Название;Логин;Пароль\nИгра;Вася;p\nПусто;;\nошибка;поля",
            &v,
        )
        .unwrap();
        assert_eq!(view["skipped"], 2);
        let (import, view) = parse("Title,URL,Username,Password,Notes,OTPAuth\nDemo,https://example.com,,p,notes,otpauth://secret", &v).unwrap();
        assert!(!view.to_string().contains("secret"));
        assert!(import.0[0].fields.last().unwrap().secret);
    }

    #[test]
    fn chosen_rows_are_atomic_and_duplicated_values_never_overwrite() {
        let mut vault = Vault::default();
        let csv = "name,username,password\nA,user,x\nA,user,x\nA,user,y";
        let (import, view) = parse(csv, &vault).unwrap();
        assert_eq!(view["rows"][1]["duplicate"], true);
        assert_eq!(view["rows"][2]["duplicate"], false);
        for bad in [&[0, 0], &[0, 1], &[0, 3]] {
            assert!(import.apply(bad, &mut vault).is_err());
            assert_eq!(vault.records().count(), 0);
        }
        import.apply(&[0], &mut vault).unwrap();
        assert!(import.apply(&[2, 0], &mut vault).is_err());
        assert_eq!(vault.records().count(), 1);
        assert_eq!(parse(csv, &vault).unwrap().1["rows"][0]["duplicate"], true);
    }

    #[test]
    fn unsafe_headers_and_excess_input_are_rejected() {
        let v = Vault::default();
        assert!(parse("title,password,password\na,b,c", &v).is_err());
        assert!(parse("title,login\na,b", &v).is_err());
        assert!(parse(&"x".repeat(4 * 1024 * 1024 + 1), &v).is_err());
        assert!(parse(&format!("name,password\n{}", "a,b\n".repeat(5001)), &v).is_err());
    }
}
