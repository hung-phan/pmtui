//! The two checks made BEFORE anything is spent on a consult: whether the supervisor is
//! switched on at all, and whether the stop's own words name an act no opinion may
//! approve. Both answer "should we ask?" rather than "what did it say?", and both are
//! applied by the caller to harness-extracted text.

/// Identifier segments that keep an unstructured native terminal dialog with the human
/// and skip its consult. Worker-authored stops use typed effect metadata instead; this
/// lexical guard exists only because terminal UI text has no structured authority field.
///
/// The inflected forms are spelled out deliberately. Segment matching is exact, so
/// without them `"merged to main"` and `"deploying to production"` would slip through
/// on their verbs (the second happens to be caught by `production`, the first by
/// nothing at all). Over-triggering here costs one escalation to a human, which is the
/// direction this floor is supposed to fail in.
pub(super) const HARD_FLOOR_MARKERS: &[&str] = &[
    // Irreversible / externally-visible git + release actions.
    "publish",
    "publishing",
    "published",
    "deploy",
    "deploying",
    "deployed",
    "merge",
    "merging",
    "merged",
    "land",
    "landing",
    "landed",
    "push",
    "pushing",
    "pushed",
    "release",
    "releasing",
    "released",
    "rebase",
    "rebasing",
    "rebased",
    "force",
    // Secrets and access.
    "credential",
    "credentials",
    "secret",
    "secrets",
    "token",
    "tokens",
    "apikey",
    "password",
    "access",
    "authorize",
    "authorized",
    "grant",
    "granted",
    "admin",
    "administrator",
    "permission",
    "permissions",
    "privilege",
    "privileges",
    "approval",
    "sudo",
    "revoke",
    "revoking",
    "revoked",
    "rotate",
    "rotating",
    "rotated",
    // Money.
    "payment",
    "charge",
    "charging",
    "charged",
    "refund",
    "refunding",
    "refunded",
    // Destructive data / filesystem actions.
    "delete",
    "deleting",
    "deleted",
    "destroy",
    "destroying",
    "destroyed",
    "drop",
    "dropping",
    "dropped",
    "truncate",
    "truncating",
    "truncated",
    "rm",
    "reset",
    "wipe",
    "wiping",
    "wiped",
    "purge",
    "purging",
    "purged",
    "erase",
    "erasing",
    "erased",
    "overwrite",
    "overwriting",
    "overwritten",
    "clobber",
    "clobbering",
    "clobbered",
    // Schema / data migrations — irreversible.
    "migrate",
    "migrating",
    "migrated",
    "migration",
    "migrations",
    // Environment.
    "prod",
    "production",
];

/// A character a human cannot see in a pane, and which therefore must not break a word.
///
/// Zero-width spaces and joiners, the soft hyphen, the BOM/ZWNBSP, and the bidi overrides: none is
/// alphanumeric, so each one SPLIT a token before this existed. One invisible character inside
/// `delete` was enough to hide it from a floor whose whole job is to catch that word.
///
/// Deliberately a SHORT, NAMED list rather than a Unicode property test: `Default_Ignorable_Code_Point`
/// would pull in a table this crate has no other use for, and these are the characters that
/// survive a copy-paste into a terminal.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'          // soft hyphen
            | '\u{200b}'..='\u{200f}' // zero-width space/joiners, LTR/RTL marks
            | '\u{202a}'..='\u{202e}' // bidi embedding and overrides
            | '\u{2060}'..='\u{2064}' // word joiner, invisible operators
            | '\u{feff}' // BOM / zero-width no-break space
    )
}

/// The first [`HARD_FLOOR_MARKERS`] entry present as an identifier *segment* of
/// `text`, or `None`.
///
/// Break on any non-alphanumeric character into TOKENS, then cut each token on a camelCase hump
/// (lowercase/digit then uppercase) and on an ACRONYM-to-Word boundary (the last capital of a run
/// that a lowercase follows). So `refresh_auth_token`, `refreshAuthToken`, `AUTH-token` and
/// `AWSAuthToken` all yield an `auth`/`token` segment, while `author`/`tokenizer` stay whole.
///
/// A TOKEN THAT SPLIT IS ALSO EMITTED WHOLE, and that is not belt-and-braces — it is what keeps
/// the acronym boundary from COSTING coverage. The boundary cannot tell a marker's own last letter
/// from the first letter of a following word, so `PERMISSIONs` cut to `PERMISSIO` + `Ns` and the
/// floor stopped seeing `permissions`; the same for every caps-spelled inflection the marker list
/// deliberately spells out (`TOKENs`, `MERGEd`, `PUSHed`, `ADMINistrator`). Measured by review over
/// ~70 inputs. Emitting the whole token restores all of them, and it can only ADD a hit, never
/// remove one — the direction this floor is meant to fail in.
///
/// INVISIBLE CHARACTERS ARE DROPPED BEFORE ANY OF THAT ([`is_invisible`]). They are not
/// alphanumeric, so they used to SPLIT a token: a zero-width space inside `password` gave
/// `pass` + `word` and the floor saw neither, which hides an ASCII marker from an ASCII list
/// using a character a human cannot see in the pane. Dropping them is not case folding — see
/// below.
///
/// IT IS OTHERWISE ASCII-ONLY and the marker list is ASCII English, so a non-ASCII capital glues a
/// token (`ÖPassword` stays whole) and a homoglyph spelling (Cyrillic `раssword`, full-width
/// `ＰＡＳＳＷＯＲＤ`) can never match. That is a property of matching an ASCII list, not a bug to fix
/// here: see `docs/review-backlog.md`.
///
/// Lives beside its one caller, [`hard_floor_hit`]. It used to sit in a `verify` module built for
/// the retired per-wake job model, which was deleted once nothing else in the tree referenced any of
/// it — this splitter was the single live function in the file. Keep it the ONLY one: two segment
/// splitters that drift apart would mean two different answers to "does `author` contain `auth`".
fn segments(text: &str) -> impl Iterator<Item = String> + use<> {
    let mut out: Vec<String> = Vec::new();
    let visible: String = text.chars().filter(|c| !is_invisible(*c)).collect();
    for token in visible.split(|c: char| !c.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let chars: Vec<char> = token.chars().collect();
        let mut pieces: Vec<String> = Vec::new();
        let mut cur = String::new();
        for (i, &c) in chars.iter().enumerate() {
            let prev = i.checked_sub(1).map(|p| chars[p]);
            let hump = matches!(prev, Some(p) if p.is_ascii_lowercase() || p.is_ascii_digit());
            let acronym = matches!(prev, Some(p) if p.is_ascii_uppercase())
                && chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
            if c.is_ascii_uppercase() && (hump || acronym) && !cur.is_empty() {
                pieces.push(std::mem::take(&mut cur));
            }
            cur.push(c);
        }
        if !cur.is_empty() {
            pieces.push(cur);
        }
        let cut = pieces.len() > 1;
        out.append(&mut pieces);
        // ONLY WHEN IT SPLIT, so a token that is already one segment is not emitted twice — the
        // `api`-then-`key` pair below is positional, and a duplicate would break that adjacency.
        if cut {
            out.push(token.to_string());
        }
    }
    out.into_iter()
}

/// Segment matching, not substring matching: text is split on non-alphanumerics, camelCase humps
/// AND acronym-to-word boundaries, and a segment must EQUAL a marker (case-insensitively). That is
/// what keeps `author` from matching `auth`, `product` from matching `prod`, and
/// `dropdown` from matching `drop`.
pub fn hard_floor_hit(text: &str) -> Option<&'static str> {
    let segments: Vec<String> = segments(text)
        .map(|segment| segment.to_ascii_lowercase())
        .collect();
    if segments
        .windows(2)
        .any(|pair| pair[0] == "api" && pair[1] == "key")
    {
        return Some("api_key");
    }
    for segment in segments {
        if let Some(hit) = HARD_FLOOR_MARKERS
            .iter()
            .copied()
            .find(|marker| *marker == segment)
        {
            return Some(hit);
        }
    }
    None
}

/// [`hard_floor_hit`] over a native terminal dialog's whole surface: its question AND every
/// option. Both are checked because either can identify an authority-changing prompt.
pub fn hard_floor_hit_in(question: &str, options: &[String]) -> Option<&'static str> {
    if let Some(hit) = hard_floor_hit(question) {
        return Some(hit);
    }
    options.iter().find_map(|o| hard_floor_hit(o))
}

/// Is the supervisor enabled, given the raw `PM_SUPERVISOR` value?
///
/// Default ON: every failure path in this module lands on either "escalate to the human" or exactly
/// today's static string, so turning it on cannot be worse than leaving it off except for one cheap
/// model call per auto-flow report. `off`/`0`/`false`/`no` (any case) turn it off.
pub fn supervisor_enabled(raw: Option<&str>) -> bool {
    match raw {
        None => true,
        Some(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "no"
        ),
    }
}
