//! Who may use the pipe (threat model R6): the one allowed user SID, at Medium integrity or above.
//! The service reads the client's SID and integrity from its token; this is the pure decision.

/// `SECURITY_MANDATORY_MEDIUM_RID`: a normal, unelevated process.
pub const MEDIUM_RID: u32 = 0x2000;

#[derive(Debug, PartialEq, Eq)]
pub enum Denied {
    OtherUser,
    LowIntegrity,
}

pub fn authorize(client_sid: &str, integrity_rid: u32, allowed_sid: &str) -> Result<(), Denied> {
    if allowed_sid.is_empty() || !client_sid.eq_ignore_ascii_case(allowed_sid) {
        return Err(Denied::OtherUser);
    }
    if integrity_rid < MEDIUM_RID {
        return Err(Denied::LowIntegrity);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HARRY: &str = "S-1-5-21-1-2-3-1001";

    #[test]
    fn the_allowed_user_at_medium_or_high_passes() {
        assert_eq!(authorize(HARRY, MEDIUM_RID, HARRY), Ok(()));
        assert_eq!(authorize(HARRY, 0x3000, HARRY), Ok(()));
    }

    #[test]
    fn another_user_or_an_empty_allowlist_fails() {
        assert_eq!(authorize("S-1-5-21-1-2-3-1002", MEDIUM_RID, HARRY), Err(Denied::OtherUser));
        assert_eq!(authorize(HARRY, MEDIUM_RID, ""), Err(Denied::OtherUser));
        assert_eq!(authorize("", MEDIUM_RID, ""), Err(Denied::OtherUser));
    }

    #[test]
    fn low_and_untrusted_integrity_fail() {
        assert_eq!(authorize(HARRY, 0x1000, HARRY), Err(Denied::LowIntegrity));
        assert_eq!(authorize(HARRY, 0, HARRY), Err(Denied::LowIntegrity));
    }
}
