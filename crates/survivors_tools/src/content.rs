use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    io::{self, Read},
    path::Path,
};

pub fn read_bounded(path: &Path, maximum_bytes: usize) -> io::Result<Vec<u8>> {
    let limit = maximum_bytes
        .checked_add(1)
        .ok_or_else(|| io::Error::other("invalid content size limit"))?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(limit as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > maximum_bytes {
        return Err(io::Error::other("content exceeds size limit"));
    }
    Ok(bytes)
}
/// Deserialize and validate a candidate before replacing the live draft.
pub fn edit_validated<T: Serialize + DeserializeOwned>(
    draft: &mut T,
    pointer: &str,
    value: Value,
    validate: impl FnOnce(&T) -> Result<(), String>,
) -> Result<(), String> {
    let mut document = serde_json::to_value(&*draft).map_err(|e| e.to_string())?;
    *document
        .pointer_mut(pointer)
        .ok_or("unknown content path")? = value;
    let candidate: T = serde_json::from_value(document).map_err(|e| e.to_string())?;
    validate(&candidate)?;
    *draft = candidate;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Draft {
        value: u32,
    }
    #[test]
    fn invalid_edits_do_not_replace_the_draft() {
        let mut draft = Draft { value: 1 };
        assert!(
            edit_validated(&mut draft, "/value", Value::from(0), |d| {
                if d.value == 0 {
                    Err("zero".into())
                } else {
                    Ok(())
                }
            })
            .is_err()
        );
        assert_eq!(draft.value, 1);
        assert!(edit_validated(&mut draft, "/value", Value::from("bad type"), |_| Ok(())).is_err());
        assert_eq!(draft.value, 1);
    }
}
