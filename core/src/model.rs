use crate::{crypto, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use zeroize::ZeroizeOnDrop;

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub label: String,
    pub value: String,
    pub secret: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    family: String,
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    account: String,
    // Exactly 48×48 RGBA. No remote URLs, file paths or compressed image
    // formats cross the sync boundary. Older records have no icon.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    avatar: String,
    pub fields: Vec<Field>,
}

// An observed-remove set. Editing replaces one known revision, never an unseen
// concurrent one. Tombstones contain random IDs only, no old field values.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Vault {
    live: BTreeMap<String, Entry>,
    removed: BTreeSet<String>,
}

const CHANGED: &str = "Запись изменилась. Откройте её заново.";
const INVALID: &str = "Некорректная запись в файле Velin.";

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Entry {
    fn validate(&self) -> Result<()> {
        const ICON_BASE64_LEN: usize = 48 * 48 * 4 / 3 * 4;
        // The raw byte count is a multiple of three. Canonical standard
        // Base64 therefore has no padding and no partial final quartet.
        if !self.avatar.is_empty()
            && (self.avatar.len() != ICON_BASE64_LEN
                || !self
                    .avatar
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/')))
        {
            return Err("Не удалось прочитать иконку. Выберите другой файл.".into());
        }
        let label_ok = |s: &str| {
            !s.trim().is_empty() && s.chars().count() <= 128 && !s.chars().any(char::is_control)
        };
        if !valid_id(&self.family)
            || !label_ok(&self.name)
            || (!self.account.is_empty() && !label_ok(&self.account))
            || self.fields.is_empty()
        {
            return Err(
                "Укажите название, хотя бы одно поле и проверьте длину подписей (до 128 символов)."
                    .into(),
            );
        }
        for f in &self.fields {
            if !label_ok(&f.label)
                || f.value.is_empty()
                || f.value.chars().count() > 8192
                || f.value.contains('\0')
            {
                return Err("Проверьте поля. Допустимо до 128 символов в названии и от 1 до 8192 в значении.".into());
            }
        }
        Ok(())
    }
}

impl Vault {
    pub fn records(&self) -> impl Iterator<Item = (&str, &[Field])> {
        self.live
            .values()
            .map(|e| (e.name.as_str(), e.fields.as_slice()))
    }
    pub fn validate(&self) -> Result<()> {
        if self.removed.iter().any(|id| !valid_id(id)) {
            return Err(INVALID.into());
        }
        for (rev, entry) in &self.live {
            if !valid_id(rev) || self.removed.contains(rev) || self.live.contains_key(&entry.family)
            {
                return Err(INVALID.into());
            }
            entry.validate()?;
        }
        Ok(())
    }

    pub fn merge(&self, other: &Self) -> Result<Self> {
        let mut next = self.clone();
        next.removed.extend(other.removed.iter().cloned());
        for (rev, value) in &other.live {
            if next.live.get(rev).is_some_and(|existing| existing != value) {
                return Err(INVALID.into());
            }
            next.live.insert(rev.clone(), value.clone());
        }
        next.live.retain(|rev, _| !next.removed.contains(rev));
        next.validate()?;
        Ok(next)
    }

    // One deterministic primary per family. Concurrent heads are visible as
    // separate copies and become independent entries when explicitly edited.
    fn rows(&self) -> impl Iterator<Item = (&str, &str, &Entry, bool)> {
        let mut seen = BTreeSet::new();
        self.live.iter().map(move |(rev, e)| {
            let conflict = !seen.insert(&e.family);
            let id = if conflict { rev } else { &e.family };
            (id.as_str(), rev.as_str(), e, conflict)
        })
    }

    pub fn list(&self) -> Vec<Value> {
        self.rows()
            .map(|(id, rev, e, conflict)| {
                let name = if conflict {
                    format!("{} · копия", e.name)
                } else {
                    e.name.clone()
                };
                let fields: Vec<_> = e
                    .fields
                    .iter()
                    .map(|f| json!({"label": f.label, "secret": f.secret}))
                    .collect();
                json!({"id":id,"revision":rev,"name":name,"account":e.account,"avatar":e.avatar,"fields":fields,"conflict":conflict})
            })
            .collect()
    }

    pub fn lookup(&self, id: &str, revision: Option<&str>) -> Result<(&str, &Entry)> {
        let (_, rev, e, _) = self
            .rows()
            .find(|(row, _, _, _)| *row == id)
            .ok_or(CHANGED)?;
        if revision.is_some_and(|r| r != rev) {
            return Err(CHANGED.into());
        }
        Ok((rev, e))
    }

    pub fn edit(&self, id: &str, revision: Option<&str>) -> Result<Value> {
        let (rev, entry) = self.lookup(id, revision)?;
        Ok(
            json!({"id":id,"revision":rev,"name":entry.name,"account":entry.account,"avatar":entry.avatar,"fields":entry.fields}),
        )
    }

    pub fn remove(&mut self, id: &str, revision: Option<&str>) -> Result<()> {
        let rev = self.lookup(id, revision)?.0.to_owned();
        self.live.remove(&rev);
        self.removed.insert(rev);
        Ok(())
    }

    pub fn save(
        &mut self,
        id: Option<&str>,
        revision: Option<&str>,
        name: &str,
        fields: Vec<Field>,
    ) -> Result<()> {
        self.save_account(id, revision, name, "", None, fields)
    }

    pub fn save_account(
        &mut self,
        id: Option<&str>,
        revision: Option<&str>,
        name: &str,
        account: &str,
        avatar: Option<&str>,
        fields: Vec<Field>,
    ) -> Result<()> {
        let (family, avatar) = match id {
            Some(id) => {
                let previous = self.lookup(id, revision)?.1;
                (id.to_owned(), avatar.unwrap_or(&previous.avatar).to_owned())
            }
            None => (crypto::id()?, avatar.unwrap_or_default().to_owned()),
        };
        let entry = Entry {
            family,
            name: name.trim().to_owned(),
            account: account.trim().to_owned(),
            avatar,
            fields,
        };
        entry.validate()?;
        let new_revision = crypto::id()?;
        if let Some(id) = id {
            self.remove(id, revision)?;
        }
        self.live.insert(new_revision, entry);
        Ok(())
    }
}
