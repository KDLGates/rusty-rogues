//! Where a run may begin, as data: the starting acts offered on the new game screen.
//!
//! A start is a named place in an act rather than the act itself, so an act can have more than
//! one. A new start is an entry in `ALL` plus whatever `Game::restart_with` must do to set a run
//! up there; until that exists it is `ready: false`, and is listed but can't be chosen.

pub struct Start {
    /// Stable key, kept in saves and in the history. Never change it once shipped.
    pub id: &'static str,
    pub act: &'static str,
    pub name: &'static str,
    /// What beginning here means, for the start selected.
    pub blurb: &'static str,
    /// Whether a run can begin here yet.
    pub ready: bool,
}

/// Every start, in the order the page lists them.
pub const ALL: &[Start] = &[
    Start {
        id: "hollowmere",
        act: "Act I",
        name: "Hollowmere",
        blurb: "The story starts here, and so should a first game: in the village, with your lantern, a little gold and \
                the abbey stair ahead of you.",
        ready: true,
    },
    Start {
        id: "road",
        act: "Act II",
        name: "The road out of Hollowmere",
        blurb: "This act isn't ready to play yet. Once it is, a new game can begin here.",
        ready: false,
    },
];

/// Where a run begins unless another start is chosen, and the one recommended: the acts are made
/// to be played on from the first.
pub const DEFAULT: &Start = &ALL[0];

/// The start with this saved key, if this build has it.
pub fn by_id(id: &str) -> Option<&'static Start> {
    ALL.iter().find(|s| s.id == id)
}

/// The key of the first start: what runs saved before there was a choice began at.
pub fn default_id() -> String {
    DEFAULT.id.to_string()
}

impl Default for &'static Start {
    fn default() -> Self {
        DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn starts_are_well_formed_and_the_first_can_be_played() {
        let ids: HashSet<_> = ALL.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), ALL.len(), "start ids are unique");
        assert!(ALL.iter().all(|s| by_id(s.id).is_some() && !s.blurb.is_empty()));
        assert!(DEFAULT.ready);
    }
}
