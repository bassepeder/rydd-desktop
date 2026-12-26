use aws_lc_rs::aead::{AES_128_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use base64::{Engine, prelude::BASE64_STANDARD};
use rydd_core::sync::SyncFile;
use serde::{Deserialize, Serialize};
use std::fmt;

// no I, L, O or U, they're easy to mix up
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Code(u128);

#[derive(Serialize, Deserialize)]
struct Sealed {
    format: i32,
    data: String,
}

#[derive(Debug, PartialEq)]
pub enum Closed {
    OtherCode,
    Unreadable,
}

impl Code {
    pub fn random() -> Result<Code, String> {
        let mut bytes = [0; 16];
        aws_lc_rs::rand::fill(&mut bytes).map_err(|e| e.to_string())?;
        Ok(Code(u128::from_be_bytes(bytes)))
    }

    pub fn parse(text: &str) -> Option<Code> {
        let values: Vec<u128> = text
            .to_uppercase()
            .bytes()
            .filter(|b| !b.is_ascii_whitespace() && *b != b'-')
            .map(|b| match b {
                b'O' => b'0',
                b'I' | b'L' => b'1',
                b => b,
            })
            .map(|b| LETTERS.iter().position(|l| *l == b).map(|i| i as u128))
            .collect::<Option<_>>()?;
        let (last, rest) = values.split_last().filter(|(_, rest)| rest.len() == 25)?;
        Some(Code(rest.iter().fold(0, |n, v| n << 5 | v) << 3 | last >> 2))
    }

    fn key(self) -> RandomizedNonceKey {
        RandomizedNonceKey::new(&AES_128_GCM, &self.0.to_be_bytes()).unwrap()
    }

    pub fn seal(self, file: &SyncFile) -> Result<String, String> {
        let mut data = serde_json::to_vec(file).map_err(|e| e.to_string())?;
        let nonce = self.key().seal_in_place_append_tag(Aad::empty(), &mut data).map_err(|e| e.to_string())?;
        let data = BASE64_STANDARD.encode([nonce.as_ref().as_slice(), &data].concat());
        serde_json::to_string(&Sealed { format: 2, data }).map_err(|e| e.to_string())
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for i in 0..26 {
            if i > 0 && i % 4 == 0 {
                f.write_str("-")?;
            }
            let value = if i < 25 { self.0 >> (123 - 5 * i) } else { self.0 << 2 };
            write!(f, "{}", LETTERS[(value & 31) as usize] as char)?;
        }
        Ok(())
    }
}

pub fn open(text: &str, code: Option<Code>) -> Result<SyncFile, Closed> {
    let sealed = serde_json::from_str::<Sealed>(text).ok().filter(|s| s.format == 2).ok_or(Closed::Unreadable)?;
    let mut data = BASE64_STANDARD.decode(sealed.data).map_err(|_| Closed::Unreadable)?;
    let (nonce, data) = data.split_at_mut_checked(NONCE_LEN).ok_or(Closed::Unreadable)?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| Closed::Unreadable)?;
    let text = code.ok_or(Closed::OtherCode)?.key().open_in_place(nonce, Aad::empty(), data).map_err(|_| Closed::OtherCode)?;
    serde_json::from_slice::<SyncFile>(text).ok().filter(|f| f.format == 1).ok_or(Closed::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rydd_core::sync::{SyncArea, SyncContent};

    fn file() -> SyncFile {
        SyncFile { format: 1, device: "laptop".into(), written_at: 1, content: SyncContent::default() }
    }

    #[test]
    fn a_code_survives_being_typed() {
        for code in [Code(0), Code(u128::MAX), Code::random().unwrap()] {
            let text = code.to_string();
            assert_eq!(text.len(), 32);
            assert_eq!(Code::parse(&text), Some(code));
            assert_eq!(
                Code::parse(&format!(" {} ", text.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l"))),
                Some(code)
            );
        }
        for wrong in ["", "K7QF", "U7QF-2M9D-TX4H-WB6R-9ZPC-3NVA-5E", "K7QF-2M9D-TX4H-WB6R-9ZPC-3NVA-5EE"] {
            assert_eq!(Code::parse(wrong), None);
        }
    }

    #[test]
    fn only_the_right_code_opens_a_file() {
        let code = Code::random().unwrap();
        let sealed = code.seal(&file()).unwrap();
        assert!(!sealed.contains("laptop"));
        assert_ne!(sealed, code.seal(&file()).unwrap());
        assert_eq!(open(&sealed, Some(code)), Ok(file()));
        assert_eq!(open(&sealed, Some(Code::random().unwrap())), Err(Closed::OtherCode));
        assert_eq!(open(&sealed, None), Err(Closed::OtherCode));
    }

    #[test]
    fn opens_a_file_sealed_by_another_app() {
        let sealed = r#"{"format":2,"data":"KZzA7KYTvIFWFUfYw6Qj4I3AVaI6XPxhbXIU9GAKFgi3ZKYlqXNX7ey6jZlBAXGkwFvvf6kiYeJtkY4oY27/lknSbwvhSTh1ybjAlEwC1LG48foqOSHpobuLfEttHwo86iKN4sqCi6Yd/9am44dqcxwaJAe/ZrtviB5bRHwcsWpZlI2fSXhRUaJ3rWiRurMYS+G+r++32N5aUaY7wZhj4vHKHgg="}"#;
        let opened = open(sealed, Code::parse("K7QF-2M9D-TX4H-WB6R-9ZPC-3NVA-5C")).unwrap();
        let areas = vec![SyncArea { uid: "a".into(), updated_at: 1, title: "Hytta på fjellet".into(), sort_order: 1.0 }];
        assert_eq!(opened, SyncFile { content: SyncContent { areas, ..Default::default() }, ..file() });
    }

    #[test]
    fn a_changed_file_does_not_open() {
        let code = Code::random().unwrap();
        let mut sealed: Sealed = serde_json::from_str(&code.seal(&file()).unwrap()).unwrap();
        let mut data = BASE64_STANDARD.decode(&sealed.data).unwrap();
        data[20] ^= 1;
        sealed.data = BASE64_STANDARD.encode(data);
        assert_eq!(open(&serde_json::to_string(&sealed).unwrap(), Some(code)), Err(Closed::OtherCode));
        assert_eq!(open(&serde_json::to_string(&file()).unwrap(), Some(code)), Err(Closed::Unreadable));
        assert_eq!(open(r#"{"format":2,"data":"AAAA"}"#, Some(code)), Err(Closed::Unreadable));
    }
}
