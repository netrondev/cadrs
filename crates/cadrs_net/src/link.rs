//! The link a document is shared by: which document, the room it is shared in, and how to
//! reach its owner.
//!
//! Like a bevy_iroh ticket, a link is a **capability**: whoever holds it knows the room, and
//! the owner lets them in with the link's permission (when link sharing is on). Turning link
//! sharing off makes every link to the document useless.
//!
//! A public document has a web link instead ([`PublicLink`]), which holds no secret.

use std::{fmt, str::FromStr};

use bevy_iroh::iroh::{EndpointAddr, PublicKey};
use cadrs_core::{DocumentId, ElementId};
use serde::{Deserialize, Serialize};

/// What a link starts with, so a mistyped or truncated paste fails with a sentence.
const PREFIX: &str = "cadrs";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareLink {
    pub document: DocumentId,
    /// The document's name when the link was made, to show before anything has arrived.
    pub name: String,
    /// The room's topic ([`cadrs_core::collab::Sharing::topic`]).
    pub topic: [u8; 32],
    /// The owner, and where they could be reached when the link was made (iroh finds them by
    /// their key when that has changed).
    pub owner: EndpointAddr,
}

/// Lower case base32, because links get pasted into chat clients that like to capitalise.
impl fmt::Display for ShareLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bytes = postcard::to_stdvec(self).map_err(|_| fmt::Error)?;
        let mut text = data_encoding::BASE32_NOPAD.encode(&bytes);
        text.make_ascii_lowercase();
        write!(f, "{PREFIX}{text}")
    }
}

impl FromStr for ShareLink {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let body = s
            .get(..PREFIX.len())
            .filter(|head| head.eq_ignore_ascii_case(PREFIX))
            .map(|_| &s[PREFIX.len()..])
            .ok_or("A cadrs link starts with \"cadrs\"")?;
        if body.is_empty() {
            return Err("The link is empty".into());
        }
        let bytes = data_encoding::BASE32_NOPAD
            .decode(body.to_ascii_uppercase().as_bytes())
            .map_err(|_| "The link is not complete")?;
        postcard::from_bytes(&bytes).map_err(|_| "The link is not complete".into())
    }
}

/// The page a public document's link opens: the browser build.
pub const APP_URL: &str = "https://cadrs.net/app/";

/// A public document's web link, `https://cadrs.net/app/?o=<owner>&d=<document>`: it names
/// the document ([`crate::public::Key`]) and whoever has it can view the document while it is
/// public.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicLink {
    /// The owner's cadrs ID (`o`).
    pub owner: String,
    /// `d`.
    pub document: DocumentId,
    /// The tab to show (`t`); the document's first when it has none by this id.
    pub tab: Option<ElementId>,
}

impl PublicLink {
    pub fn key(&self) -> crate::public::Key {
        (self.owner.clone(), self.document)
    }

    /// The link a page's address holds (`location.search`), if it holds one: `None` for an
    /// address that names neither an owner nor a document.
    pub fn from_query(query: &str) -> Option<Result<Self, String>> {
        let query = query.trim_start_matches('?');
        let has = |key: &str| pairs(query).any(|(k, _)| k == key);
        (has("o") || has("d")).then(|| parse_query(query))
    }
}

/// A query's `key=value` pairs.
fn pairs(query: &str) -> impl Iterator<Item = (&str, &str)> {
    query.split('&').filter_map(|p| p.split_once('='))
}

fn parse_query(query: &str) -> Result<PublicLink, String> {
    let value = |key: &str| pairs(query).find(|(k, _)| *k == key).map(|(_, v)| v.trim());
    let owner = value("o").ok_or("The link does not say whose document it is")?;
    let owner = owner
        .parse::<PublicKey>()
        .map_err(|_| "The link's owner is not a cadrs ID")?;
    let document = value("d").ok_or("The link does not say which document it is")?;
    let document = document
        .parse()
        .map_err(|_| "The link's document is not a document's id")?;
    Ok(PublicLink {
        owner: owner.to_string(),
        document: DocumentId(document),
        // A tab that can't be read costs the tab, not the document.
        tab: value("t").and_then(|t| t.parse().ok()).map(ElementId),
    })
}

impl fmt::Display for PublicLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            owner,
            document,
            tab,
        } = self;
        write!(f, "{APP_URL}?o={owner}&d={}", document.0.simple())?;
        match tab {
            Some(tab) => write!(f, "&t={}", tab.0.simple()),
            None => Ok(()),
        }
    }
}

/// The address as pasted, or its query alone.
impl FromStr for PublicLink {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let query = s.split_once('?').map_or(s, |(_, q)| q);
        parse_query(query.split('#').next().unwrap_or(query))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_iroh::iroh::SecretKey;

    fn link() -> ShareLink {
        ShareLink {
            document: DocumentId::new(),
            name: "Bracket".into(),
            topic: [7; 32],
            owner: EndpointAddr::new(SecretKey::generate().public()),
        }
    }

    #[test]
    fn round_trips_through_a_chat_client() {
        let l = link();
        let mangled = format!("  {}  ", l.to_string().to_uppercase());
        assert_eq!(mangled.parse::<ShareLink>().unwrap(), l);
    }

    #[test]
    fn bad_input_says_what_is_wrong() {
        assert!("".parse::<ShareLink>().is_err());
        assert!("cadrs".parse::<ShareLink>().is_err());
        assert!("chanabc".parse::<ShareLink>().is_err());
        let text = link().to_string();
        assert!(text[..20].parse::<ShareLink>().is_err());
    }

    fn public() -> PublicLink {
        PublicLink {
            owner: SecretKey::generate().public().to_string(),
            document: DocumentId::new(),
            tab: None,
        }
    }

    #[test]
    fn a_public_link_is_an_address_of_the_page() {
        let l = PublicLink {
            owner: SecretKey::from_bytes(&[3; 32]).public().to_string(),
            document: DocumentId::from_u128(0xd0c),
            tab: None,
        };
        let text = l.to_string();
        assert_eq!(
            text,
            format!(
                "https://cadrs.net/app/?o={}&d=00000000000000000000000000000d0c",
                l.owner
            )
        );
        assert_eq!(text.parse::<PublicLink>().unwrap(), l);
    }

    #[test]
    fn a_public_link_round_trips_with_its_tab() {
        let l = PublicLink {
            tab: Some(ElementId::new()),
            ..public()
        };
        let text = l.to_string();
        assert_eq!(text.parse::<PublicLink>().unwrap(), l);
        // Other parameters, their order and a fragment don't matter, nor the id's hyphens.
        let other = format!(
            "http://localhost:8000/?webgl2&t={}&d={}&o={}#top",
            l.tab.unwrap(),
            l.document,
            l.owner
        );
        assert_eq!(other.parse::<PublicLink>().unwrap(), l);
        let query = text.split_once('?').unwrap().1;
        assert_eq!(PublicLink::from_query(query), Some(Ok(l.clone())));
        assert_eq!(PublicLink::from_query(&format!("?{query}")), Some(Ok(l)));
    }

    #[test]
    fn a_tab_that_cannot_be_read_costs_only_the_tab() {
        let l = public();
        assert_eq!(format!("{l}&t=nonsense").parse::<PublicLink>().unwrap(), l);
    }

    #[test]
    fn an_address_without_a_link_is_not_one() {
        assert_eq!(PublicLink::from_query(""), None);
        assert_eq!(PublicLink::from_query("?quick-start"), None);
        let l = public();
        assert!(PublicLink::from_query(&format!("?o={}", l.owner)).is_some_and(|r| r.is_err()));
        assert!(PublicLink::from_query(&format!("?d={}", l.document)).is_some_and(|r| r.is_err()));
        assert!(
            format!("?o=me&d={}", l.document)
                .parse::<PublicLink>()
                .is_err()
        );
        assert!(
            format!("?o={}&d=that", l.owner)
                .parse::<PublicLink>()
                .is_err()
        );
        // A share link is not a public link.
        assert!(link().to_string().parse::<PublicLink>().is_err());
    }
}
