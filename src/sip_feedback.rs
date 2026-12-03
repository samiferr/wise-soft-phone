//! Plain-language explanations of SIP failures.
//!
//! Every message says what happened from the user's point of view and, where
//! the user can do something about it, what to do next. The SIP status code is
//! kept at the end in parentheses so it can be matched against PBX logs.

/// Explains why an outgoing call did not connect.
pub fn call_failure(status_code: u16) -> String {
    let text = match status_code {
        400 => "The PBX could not read the call request.",
        401 | 407 => "The PBX asked for your password again. Sign out and sign in again.",
        402 => "The PBX says this call needs payment or a calling plan.",
        403 => {
            "The PBX refused this call. Your account may not be allowed to call this number, \
             or your sign-in is no longer valid. Sign in again."
        }
        404 | 604 => "That number does not exist on the PBX. Check the extension and try again.",
        405 | 501 => "The PBX does not support this kind of call.",
        408 => "No answer. The call timed out before anyone picked up.",
        410 => "That number is no longer in service.",
        413 | 414 => "The PBX rejected the call because the request was too large.",
        415 | 488 | 606 => {
            "The other phone cannot use the same audio format (codec). \
             Check the codec settings on both phones."
        }
        416 | 484 => "The number is incomplete or not valid. Check it and try again.",
        420 | 421 => "The PBX needs a feature this app does not support.",
        423 => "The PBX rejected the call timing settings.",
        480 => {
            "The person you called is unavailable: no phone is signed in to that extension \
             right now. Try again later."
        }
        481 => "The call was lost by the PBX. Try again.",
        482 | 483 => "The call looped inside the PBX. Contact the PBX administrator.",
        485 => "That number matches more than one destination. Dial the full extension.",
        486 | 600 => "The person you called is busy.",
        487 => "Call canceled.",
        491 => "Both phones changed the call at the same time. Try again.",
        493 => "The other phone could not decrypt the call.",
        500 => "The PBX had an internal error. Try again in a moment.",
        502 => "The PBX could not reach the other side of the call.",
        503 => "The PBX is temporarily unavailable or overloaded. Try again in a moment.",
        504 => "The other side of the call did not respond in time.",
        505 | 513 => "The PBX could not handle this SIP request.",
        580 => "The call could not meet the PBX media requirements.",
        603 => "The person you called declined the call.",
        0 => "The call could not be established. Check your network connection.",
        _ => match status_code / 100 {
            4 => "The PBX could not complete the call.",
            5 => "The PBX failed while setting up the call. Try again in a moment.",
            6 => "The person you called is not taking calls.",
            _ => "The call could not be established.",
        },
    };
    with_code(text, status_code)
}

/// Explains why the PBX did not accept the account. `detail` is the failure
/// text reported by the SIP stack, which starts with the status code when the
/// PBX answered.
pub fn registration_failure(detail: Option<&str>) -> String {
    let Some(code) = detail.and_then(leading_status_code) else {
        return "Sign-in failed. Check the SIP account and the PBX connection.".into();
    };
    let text = match code {
        401 | 407 => "Wrong username or password. Check the SIP username and password.",
        403 => {
            "The PBX refused this account. Check the username, the password and the \
             server name."
        }
        404 => "This user does not exist on the PBX. Check the SIP username.",
        408 => "The PBX did not answer in time. Check the server address and your network.",
        423 => "The PBX asked for a longer registration interval.",
        480 | 503 => "The PBX is temporarily unavailable or overloaded. Try again in a moment.",
        _ => match code / 100 {
            4 => "The PBX rejected the sign-in request.",
            5 => "The PBX had an error while signing you in. Try again in a moment.",
            _ => "Sign-in failed. Check the SIP account and the PBX connection.",
        },
    };
    with_code(text, code)
}

fn with_code(text: &str, status_code: u16) -> String {
    if status_code == 0 {
        text.into()
    } else {
        format!("{text} ({status_code})")
    }
}

fn leading_status_code(detail: &str) -> Option<u16> {
    let digits = detail.trim_start().get(..3)?;
    let code: u16 = digits.parse().ok()?;
    (300..700).contains(&code).then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_call_failure_code_has_a_message_with_its_code() {
        for code in 300..700 {
            let message = call_failure(code);
            assert!(message.ends_with(&format!("({code})")), "{message}");
            assert!(message.len() > 15, "{message}");
        }
    }

    #[test]
    fn common_call_failures_explain_the_cause() {
        assert!(call_failure(480).contains("no phone is signed in"));
        assert!(call_failure(486).contains("busy"));
        assert!(call_failure(404).contains("does not exist"));
        assert!(call_failure(603).contains("declined"));
        assert!(call_failure(488).contains("audio format"));
        assert!(call_failure(503).contains("temporarily unavailable"));
        assert_eq!(
            call_failure(0),
            "The call could not be established. Check your network connection."
        );
    }

    #[test]
    fn registration_failures_read_the_status_code() {
        assert!(
            registration_failure(Some("401 REGISTER authentication failed"))
                .starts_with("Wrong username or password")
        );
        assert!(registration_failure(Some("403 Forbidden")).ends_with("(403)"));
        assert!(
            registration_failure(Some("503 Service Unavailable after 2 retry attempt(s)"))
                .contains("temporarily unavailable")
        );
        assert!(registration_failure(Some("404 Not Found")).contains("does not exist"));
    }

    #[test]
    fn registration_failures_without_a_code_stay_generic() {
        let generic = "Sign-in failed. Check the SIP account and the PBX connection.";
        assert_eq!(registration_failure(None), generic);
        assert_eq!(registration_failure(Some("transport closed")), generic);
        assert_eq!(registration_failure(Some("200 unexpected")), generic);
    }
}
