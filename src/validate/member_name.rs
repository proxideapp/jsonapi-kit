//! JSON:API member-name rules: ASCII alnum + U+0080+, no leading/trailing `-` `_` space.

use crate::error::MemberNameError;

/// Characters permitted anywhere in a member name, including at the ends.
pub(crate) fn is_globally_allowed(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || (ch as u32) >= 0x80
}

/// Characters permitted in a member name, including those only legal inside.
pub(crate) fn is_allowed_inside(ch: char) -> bool {
    is_globally_allowed(ch) || matches!(ch, '-' | '_' | ' ')
}

/// Check a member name against the JSON:API member-name rules.
///
/// # Example
///
/// ```
/// use jsonapi_kit::{check_member_name, MemberNameError};
///
/// assert!(check_member_name("first-name").is_ok());
/// assert_eq!(
///     check_member_name("-leading"),
///     Err(MemberNameError::BadBoundary('-'))
/// );
/// ```
pub fn check_member_name(name: &str) -> Result<(), MemberNameError> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(MemberNameError::Empty);
    };

    check_boundary(first)?;
    if let Some(last) = name.chars().next_back() {
        check_boundary(last)?;
    }

    // The ends are already cleared; everything between them only has to be a
    // legal interior character.
    for ch in name.chars() {
        if !is_allowed_inside(ch) {
            return Err(MemberNameError::ForbiddenCharacter(ch));
        }
    }

    Ok(())
}

/// Check a character that sits at the first or last position of a name.
fn check_boundary(ch: char) -> Result<(), MemberNameError> {
    if is_globally_allowed(ch) {
        Ok(())
    } else if is_allowed_inside(ch) {
        Err(MemberNameError::BadBoundary(ch))
    } else {
        Err(MemberNameError::ForbiddenCharacter(ch))
    }
}

/// True for an @-member, such as `@context`.
///
/// The specification allows an @-member anywhere and tells a JSON:API
/// processor to ignore it, so the member-name rules do not apply to it.
pub(crate) fn is_at_member(name: &str) -> bool {
    name.starts_with('@')
}

/// True when a name is namespaced by an extension, as in `atomic:operations`.
///
/// Extension members are the one legitimate reason for a top-level member the
/// base specification does not define, so validation lets them through.
pub(crate) fn is_extension_member(name: &str) -> bool {
    match name.split_once(':') {
        Some((namespace, member)) => {
            !namespace.is_empty()
                && !member.is_empty()
                && check_member_name(namespace).is_ok()
                && check_member_name(member).is_ok()
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_classes() {
        for ch in ['a', 'Z', '0', '9', 'é', '漢'] {
            assert!(is_globally_allowed(ch), "{ch} should be globally allowed");
            assert!(is_allowed_inside(ch));
        }

        for ch in ['-', '_', ' '] {
            assert!(!is_globally_allowed(ch), "{ch} should be inside-only");
            assert!(is_allowed_inside(ch));
        }

        for ch in ['+', '/', '.', '!', ':'] {
            assert!(!is_allowed_inside(ch), "{ch} should be forbidden");
        }
    }

    #[test]
    fn extension_members() {
        assert!(is_extension_member("atomic:operations"));
        assert!(!is_extension_member("plain"));
        assert!(!is_extension_member(":operations"));
        assert!(!is_extension_member("atomic:"));
        assert!(!is_extension_member("bad+name:x"));
        // A space is deprecated but still legal, so this one does qualify.
        assert!(is_extension_member("bad name:x"));
    }
}
