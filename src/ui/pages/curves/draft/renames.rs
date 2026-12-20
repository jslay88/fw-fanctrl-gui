//! Which strategy of a draft is which strategy of the service.

use std::collections::BTreeMap;

/// Strategies renamed in a draft: their current name by original name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Renames(pub BTreeMap<String, String>);

impl Renames {
    /// What the strategy originally called `name` is called now.
    pub fn current<'a>(&'a self, name: &'a str) -> &'a str {
        self.0.get(name).map_or(name, String::as_str)
    }

    /// What the strategy now called `name` was originally called; `None` if
    /// that name was taken over by a new strategy.
    pub fn original<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        let renamed = self.0.iter().find(|(_, current)| *current == name);
        match renamed {
            Some((original, _)) => Some(original),
            None => (!self.0.contains_key(name)).then_some(name),
        }
    }

    pub fn rename(&mut self, from: &str, to: &str) {
        let Some(original) = self.original(from).map(str::to_owned) else {
            return;
        };
        if original == to {
            self.0.remove(&original);
        } else {
            self.0.insert(original, to.to_owned());
        }
    }

    /// Forgets a strategy that was deleted.
    pub fn delete(&mut self, name: &str) {
        self.0.retain(|_, current| current != name);
    }

    /// The renames left to make after `done`, an earlier state of these.
    pub fn since(&self, done: &Self) -> Self {
        let originals = self.0.keys().chain(done.0.keys());
        Self(
            originals
                .map(|name| (done.current(name), self.current(name)))
                .filter(|(before, after)| before != after)
                .map(|(before, after)| (before.to_owned(), after.to_owned()))
                .collect(),
        )
    }
}
