use std::fmt;

use crate::RuntimeKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Version {
        Version { major, minor, patch }
    }

    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.split('.').map(number);
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(Some(major)), Some(Some(minor)), Some(Some(patch)), None) => Some(Version { major, minor, patch }),
            _ => None,
        }
    }
}

fn number(part: &str) -> Option<u32> {
    if part.is_empty() || part.len() > 9 || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VersionRange {
    pub floor: Version,
    pub below: Version,
    pub tested: Version,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fit {
    Tested,
    NewerThanTested,
    TooOld,
    TooNew,
}

impl VersionRange {
    pub fn fit(&self, version: Version) -> Fit {
        if version < self.floor {
            Fit::TooOld
        } else if version >= self.below {
            Fit::TooNew
        } else if version > self.tested {
            Fit::NewerThanTested
        } else {
            Fit::Tested
        }
    }
}

pub(crate) fn read_version(kind: RuntimeKind, output: &str) -> Option<Version> {
    let line = output.lines().map(str::trim).find(|l| !l.is_empty())?;
    let token = match kind {
        RuntimeKind::Claude => line.split_whitespace().next()?,
        RuntimeKind::Codex => line.strip_prefix("codex-cli ")?.split_whitespace().next()?,
    };
    Version::parse(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_strictly() {
        assert_eq!(Version::parse("2.1.317"), Some(Version::new(2, 1, 317)));
        assert_eq!(Version::parse("0.166.0"), Some(Version::new(0, 166, 0)));
        for bad in ["", "2.1", "2.1.3.4", "2.1.x", "+2.1.3", "2.1.3-beta", "2..3", "2.1.9999999999", " 2.1.3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn each_runtime_s_version_line_is_read_in_its_own_form() {
        assert_eq!(read_version(RuntimeKind::Claude, "2.1.317 (Claude Code)\n"), Some(Version::new(2, 1, 317)));
        assert_eq!(read_version(RuntimeKind::Claude, "\n  2.2.0\n"), Some(Version::new(2, 2, 0)));
        assert_eq!(read_version(RuntimeKind::Codex, "codex-cli 0.166.0\n"), Some(Version::new(0, 166, 0)));
        assert_eq!(read_version(RuntimeKind::Codex, "0.166.0\n"), None);
        assert_eq!(read_version(RuntimeKind::Claude, "Claude Code 2.1.317"), None);
        assert_eq!(read_version(RuntimeKind::Claude, ""), None);
    }

    #[test]
    fn the_ranges_decide_tested_newer_too_old_and_too_new() {
        let claude = RuntimeKind::Claude.range();
        assert_eq!(claude.fit(Version::new(2, 1, 317)), Fit::Tested);
        assert_eq!(claude.fit(Version::new(2, 1, 286)), Fit::Tested);
        assert_eq!(claude.fit(Version::new(2, 1, 318)), Fit::NewerThanTested);
        assert_eq!(claude.fit(Version::new(2, 9, 0)), Fit::NewerThanTested);
        assert_eq!(claude.fit(Version::new(2, 1, 285)), Fit::TooOld);
        assert_eq!(claude.fit(Version::new(1, 9, 999)), Fit::TooOld);
        assert_eq!(claude.fit(Version::new(3, 0, 0)), Fit::TooNew);
        let codex = RuntimeKind::Codex.range();
        assert_eq!(codex.fit(Version::new(0, 166, 0)), Fit::Tested);
        assert_eq!(codex.fit(Version::new(0, 167, 2)), Fit::NewerThanTested);
        assert_eq!(codex.fit(Version::new(0, 165, 9)), Fit::TooOld);
        assert_eq!(codex.fit(Version::new(1, 0, 0)), Fit::TooNew);
    }
}
