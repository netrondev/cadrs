//! The pop-up toolbars (Tab beside the pointer) as the user arranged them, one per mode
//! (sketch, part, assembly, drawing, …), kept beside the preferences (`popup-toolbars.ron`).
//! A mode shows every tool of its toolbar unless the user dragged some out, so a tool added
//! to the toolbar later shows in the pop-up too.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "popup-toolbars.ron";

/// Every mode's arrangement, by mode key ("part", "sketch", …).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PopupToolbars {
    #[serde(default)]
    pub modes: BTreeMap<String, PopupToolbar>,
}

/// What the user changed of one mode's pop-up; the default shows every tool in toolbar order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PopupToolbar {
    /// Tool ids in the order they show, once a tool was dragged; a shown tool not listed
    /// follows those that are, in toolbar order.
    #[serde(default)]
    pub order: Vec<String>,
    /// Tool ids dragged out of the pop-up.
    #[serde(default)]
    pub hidden: Vec<String>,
}

impl PopupToolbar {
    /// `ids` (the mode's tools in toolbar order) split into those shown, in the order they
    /// show, and those not shown, in toolbar order. Tools in `off` are not shown until the user
    /// drags them in.
    pub fn arrange(&self, ids: &[String], off: &[String]) -> (Vec<String>, Vec<String>) {
        let (hidden, mut shown): (Vec<String>, Vec<String>) = ids.iter().cloned().partition(|id| {
            self.hidden.contains(id) || (off.contains(id) && !self.order.contains(id))
        });
        // (A stable sort: unlisted tools keep their toolbar order after the listed ones.)
        shown.sort_by_key(|id| {
            self.order
                .iter()
                .position(|o| o == id)
                .unwrap_or(usize::MAX)
        });
        (shown, hidden)
    }

    /// Puts tool `id` among the shown tools before `before` (none: last), or among the hidden
    /// ones when `shown` is false.
    pub fn place(
        &mut self,
        ids: &[String],
        off: &[String],
        id: &str,
        before: Option<&str>,
        shown: bool,
    ) {
        let (mut list, _) = self.arrange(ids, off);
        list.retain(|t| t != id);
        if shown {
            let at = before
                .and_then(|b| list.iter().position(|t| t == b))
                .unwrap_or(list.len());
            list.insert(at, id.to_string());
            self.hidden.retain(|t| t != id);
        } else if !self.hidden.iter().any(|t| t == id) {
            self.hidden.push(id.to_string());
        }
        self.order = list;
    }
}

impl PopupToolbars {
    /// Mode `mode`'s arrangement (the default when the user changed nothing).
    pub fn mode(&self, mode: &str) -> PopupToolbar {
        self.modes.get(mode).cloned().unwrap_or_default()
    }

    pub fn mode_mut(&mut self, mode: &str) -> &mut PopupToolbar {
        self.modes.entry(mode.to_string()).or_default()
    }

    /// Back to every tool in toolbar order.
    pub fn reset(&mut self, mode: &str) {
        self.modes.remove(mode);
    }

    pub fn path(root: &Path) -> PathBuf {
        root.join(FILE)
    }

    /// Reads the arrangements from a store root; the defaults when there is no file or it
    /// can't be read.
    pub fn load(root: &Path) -> Self {
        cadrs_fs::read_to_string(Self::path(root))
            .ok()
            .and_then(|s| ron::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Writes the arrangements into a store root.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(io::Error::other)?;
        cadrs_fs::create_dir_all(root)?;
        let path = Self::path(root);
        let tmp = path.with_extension("tmp");
        cadrs_fs::write(&tmp, text)?;
        cadrs_fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Vec<String> {
        ["a", "b", "c", "d"].map(String::from).to_vec()
    }

    #[test]
    fn tools_are_moved_hidden_and_shown_again() {
        let mut t = PopupToolbar::default();
        assert_eq!(t.arrange(&ids(), &[]), (ids(), vec![]));
        t.place(&ids(), &[], "d", Some("a"), true);
        assert_eq!(t.arrange(&ids(), &[]).0, ["d", "a", "b", "c"]);
        t.place(&ids(), &[], "b", None, false);
        assert_eq!(
            t.arrange(&ids(), &[]),
            (vec!["d".into(), "a".into(), "c".into()], vec!["b".into()])
        );
        // Shown again where it was dropped.
        t.place(&ids(), &[], "b", Some("d"), true);
        assert_eq!(
            t.arrange(&ids(), &[]),
            (["b", "d", "a", "c"].map(String::from).to_vec(), vec![])
        );
        // A tool the toolbar gains later shows, last.
        let more = [ids(), vec!["e".into()]].concat();
        assert_eq!(t.arrange(&more, &[]).0, ["b", "d", "a", "c", "e"]);
        // A tool off by default shows once dragged in, and stays off otherwise.
        let mut u = PopupToolbar::default();
        let off = vec!["c".to_string()];
        assert_eq!(u.arrange(&ids(), &off).1, ["c"]);
        u.place(&ids(), &off, "c", Some("a"), true);
        assert_eq!(
            u.arrange(&ids(), &off),
            (["c", "a", "b", "d"].map(String::from).to_vec(), vec![])
        );
        let mut all = PopupToolbars::default();
        *all.mode_mut("part") = t.clone();
        let text = ron::to_string(&all).unwrap();
        assert_eq!(ron::from_str::<PopupToolbars>(&text).unwrap(), all);
        all.reset("part");
        assert_eq!(all.mode("part"), PopupToolbar::default());
    }
}
