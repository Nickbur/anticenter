//! Sync between the owner's computers and the sign-in to it (spec 5).
//!
//! The prototype has no server and no mail: the account of the demo, the code
//! in its email and its passphrase are fixed here, and every other address is
//! the first computer of a new account.

use jiff::ToSpan;
use jiff::civil::DateTime;
use std::hash::{BuildHasher, Hasher, RandomState};

/// A new code can be asked for this many seconds after the last one.
pub const RESEND_AFTER: u32 = 30;
const CODE_LENGTH: usize = 6;
const PASSPHRASE_MIN: usize = 12;

/// The account of the demo, which already syncs another computer.
pub const DEMO_EMAIL: &str = "olena.marchuk@example.com";
/// The code the prototype's mail "sends"; any other code is wrong.
pub const DEMO_CODE: &str = "408217";
/// The passphrase and the recovery code of the demo account's data.
pub const DEMO_PASSPHRASE: &str = "orbit lantern meadow 41";
pub const DEMO_RECOVERY: &str = "K7QM-2XPD-V9HT-RC4N-8WJL-ZD3F-6BYE-M5GA";

const THIS_COMPUTER: &str = if cfg!(target_os = "macos") {
    "macOS"
} else {
    "Windows"
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Email,
    Code,
    SetPassphrase,
    Recovery,
    Unlock,
    UnlockWithRecovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassphraseProblem {
    TooShort,
    DoNotMatch,
}

impl PassphraseProblem {
    pub fn text(self) -> &'static str {
        match self {
            PassphraseProblem::TooShort => "Use at least 12 characters",
            PassphraseProblem::DoNotMatch => "The two don't match",
        }
    }
}

/// Eight groups of four letters and digits; the letters and digits that look
/// alike (0 and O, 1 and I) are left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryCode(String);

impl RecoveryCode {
    const ALPHABET: &'static [u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    const GROUPS: usize = 8;
    const GROUP: usize = 4;

    /// A code nobody can guess: the random keys of the standard library's
    /// hasher are the source.
    pub fn generate() -> RecoveryCode {
        let state = RandomState::new();
        let mut bits = Vec::new();
        for round in 0u32..4 {
            let mut hasher = state.build_hasher();
            hasher.write_u32(round);
            bits.extend(hasher.finish().to_le_bytes());
        }
        let letters = bits
            .into_iter()
            .take(Self::GROUPS * Self::GROUP)
            .map(|byte| char::from(Self::ALPHABET[usize::from(byte) % Self::ALPHABET.len()]))
            .collect::<Vec<char>>();
        let groups: Vec<String> = letters
            .chunks(Self::GROUP)
            .map(|group| group.iter().collect())
            .collect();
        RecoveryCode(groups.join("-"))
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    pub fn groups(&self) -> Vec<&str> {
        self.0.split('-').collect()
    }
}

/// A code as typed: groups apart or together, in any case.
fn plain_code(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase()
}

/// The steps from the address to the keys; the fields' texts stay in the
/// window, the rules and what the server would say are here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignIn {
    step: Step,
    email: String,
    /// Seconds since the last code was sent.
    waited: u32,
    /// What was typed at this step is wrong.
    wrong: bool,
    email_wrong: bool,
    problem: Option<PassphraseProblem>,
    recovery: Option<RecoveryCode>,
    saved: bool,
    /// The recovery code was copied to the clipboard.
    copied: bool,
}

impl Default for SignIn {
    fn default() -> SignIn {
        SignIn {
            step: Step::Email,
            email: String::new(),
            waited: 0,
            wrong: false,
            email_wrong: false,
            problem: None,
            recovery: None,
            saved: false,
            copied: false,
        }
    }
}

fn looks_like_email(text: &str) -> bool {
    let Some((name, domain)) = text.split_once('@') else {
        return false;
    };
    !name.is_empty()
        && !text.contains(char::is_whitespace)
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

impl SignIn {
    pub fn step(&self) -> Step {
        self.step
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    pub fn is_wrong(&self) -> bool {
        self.wrong
    }

    pub fn email_is_wrong(&self) -> bool {
        self.email_wrong
    }

    pub fn problem(&self) -> Option<PassphraseProblem> {
        self.problem
    }

    pub fn recovery(&self) -> Option<&RecoveryCode> {
        self.recovery.as_ref()
    }

    pub fn has_saved_code(&self) -> bool {
        self.saved
    }

    pub fn has_copied_code(&self) -> bool {
        self.copied
    }

    pub fn set_copied_code(&mut self) {
        self.copied = true;
    }

    pub fn set_saved_code(&mut self, saved: bool) {
        self.saved = saved;
    }

    /// The account the address belongs to already syncs another computer.
    fn is_known(&self) -> bool {
        self.email.eq_ignore_ascii_case(DEMO_EMAIL)
    }

    /// "Send code": the next step when `email` is an address.
    pub fn send_code(&mut self, email: &str) -> bool {
        let email = email.trim();
        self.email_wrong = !looks_like_email(email);
        if self.email_wrong {
            return false;
        }
        self.email = email.into();
        self.step = Step::Code;
        self.waited = 0;
        self.wrong = false;
        true
    }

    /// Time passes while the code is awaited.
    pub fn tick(&mut self, seconds: u32) {
        self.waited = self.waited.saturating_add(seconds);
    }

    /// Seconds until a new code can be asked for; 0 when it can.
    pub fn resend_in(&self) -> u32 {
        RESEND_AFTER.saturating_sub(self.waited)
    }

    /// "Send a new code": allowed once the wait is over.
    pub fn resend(&mut self) -> bool {
        if self.resend_in() > 0 {
            return false;
        }
        self.waited = 0;
        self.wrong = false;
        true
    }

    /// The six digits are in: right ones lead on, wrong ones are said.
    pub fn submit_code(&mut self, code: &str) -> bool {
        let code: String = code.chars().filter(char::is_ascii_digit).collect();
        if code.len() != CODE_LENGTH || code != DEMO_CODE {
            self.wrong = true;
            return false;
        }
        self.wrong = false;
        self.step = if self.is_known() {
            Step::Unlock
        } else {
            Step::SetPassphrase
        };
        true
    }

    /// First computer: the passphrase and its repeat; the recovery code is
    /// made once they are right.
    pub fn set_passphrase(&mut self, passphrase: &str, repeat: &str) -> bool {
        self.problem = if passphrase.chars().count() < PASSPHRASE_MIN {
            Some(PassphraseProblem::TooShort)
        } else if passphrase != repeat {
            Some(PassphraseProblem::DoNotMatch)
        } else {
            None
        };
        if self.problem.is_some() {
            return false;
        }
        self.recovery = Some(RecoveryCode::generate());
        self.saved = false;
        self.copied = false;
        self.step = Step::Recovery;
        true
    }

    /// "Start syncing": possible once the owner has saved the code.
    pub fn finish_setup(&self) -> bool {
        self.step == Step::Recovery && self.saved
    }

    /// Another computer: the passphrase opens the data or does not.
    pub fn unlock(&mut self, passphrase: &str) -> bool {
        self.wrong = passphrase != DEMO_PASSPHRASE;
        !self.wrong
    }

    /// "Use the recovery code" in place of the passphrase.
    pub fn use_recovery(&mut self) {
        self.step = Step::UnlockWithRecovery;
        self.wrong = false;
    }

    pub fn unlock_with_recovery(&mut self, code: &str) -> bool {
        self.wrong = plain_code(code) != plain_code(DEMO_RECOVERY);
        !self.wrong
    }

    /// The account this sign-in leads to, once the keys are in.
    pub fn account(&self, now: DateTime) -> Account {
        Account::join(&self.email, self.is_known(), now)
    }
}

/// What a signed-in account syncs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Data {
    Bookmarks,
    Passwords,
    History,
    Tabs,
}

impl Data {
    pub const ALL: [Data; 4] = [Data::Bookmarks, Data::Passwords, Data::History, Data::Tabs];

    pub fn label(self) -> &'static str {
        match self {
            Data::Bookmarks => "Bookmarks",
            Data::Passwords => "Passwords",
            Data::History => "History",
            Data::Tabs => "Open tabs",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Data::Bookmarks => "bookmarks",
            Data::Passwords => "passwords",
            Data::History => "history",
            Data::Tabs => "tabs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Computer {
    pub id: u64,
    pub name: String,
    /// When it last synced; `None` for this computer.
    pub seen: Option<DateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub email: String,
    pub computers: Vec<Computer>,
    pub synced: Option<DateTime>,
    /// The last try ended for want of a connection.
    pub failed: bool,
    syncing: [bool; 4],
}

impl Account {
    /// An account on this computer, which `has_others` say syncs another one.
    pub fn join(email: &str, has_others: bool, now: DateTime) -> Account {
        let mut computers = vec![Computer {
            id: 0,
            name: THIS_COMPUTER.into(),
            seen: None,
        }];
        if has_others {
            computers.push(Computer {
                id: 1,
                name: "MacBook".into(),
                seen: now.checked_sub(3.hours()).ok(),
            });
        }
        Account {
            email: email.into(),
            computers,
            synced: Some(now),
            failed: false,
            syncing: [true; 4],
        }
    }

    pub fn syncs(&self, data: Data) -> bool {
        self.syncing[data as usize]
    }

    pub fn toggle(&mut self, data: Data) {
        let flag = &mut self.syncing[data as usize];
        *flag = !*flag;
    }

    /// The other computers can be removed; this one cannot.
    pub fn remove_computer(&mut self, id: u64) {
        self.computers
            .retain(|computer| computer.id != id || computer.seen.is_none());
    }

    /// "Sync now": a try that reaches the server.
    pub fn sync_now(&mut self, now: DateTime) {
        self.synced = Some(now);
        self.failed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::datetime;

    const NOW: DateTime = datetime(2026, 12, 21, 11, 20, 0, 0);

    fn at_code(email: &str) -> SignIn {
        let mut sign_in = SignIn::default();
        assert!(sign_in.send_code(email));
        sign_in
    }

    #[test]
    fn the_address_has_to_look_like_one() {
        let mut sign_in = SignIn::default();
        for wrong in [
            "",
            "olena",
            "olena@",
            "@example.com",
            "a b@example.com",
            "a@b",
            "a@@b.c",
            "a@.com",
        ] {
            assert!(!sign_in.send_code(wrong), "{wrong}");
            assert!(sign_in.email_is_wrong());
            assert_eq!(sign_in.step(), Step::Email);
        }
        assert!(sign_in.send_code("  olena.marchuk@example.com "));
        assert!(!sign_in.email_is_wrong());
        assert_eq!(sign_in.step(), Step::Code);
        assert_eq!(sign_in.email(), "olena.marchuk@example.com");
    }

    #[test]
    fn a_new_code_can_be_asked_for_after_thirty_seconds() {
        let mut sign_in = at_code(DEMO_EMAIL);
        assert_eq!(sign_in.resend_in(), 30);
        assert!(!sign_in.resend());
        sign_in.tick(6);
        assert_eq!(sign_in.resend_in(), 24);
        sign_in.tick(23);
        assert_eq!(sign_in.resend_in(), 1);
        assert!(!sign_in.resend());
        sign_in.tick(1);
        assert_eq!(sign_in.resend_in(), 0);
        assert!(sign_in.resend());
        assert_eq!(sign_in.resend_in(), 30, "the wait starts again");
        sign_in.tick(500);
        assert_eq!(sign_in.resend_in(), 0);
    }

    #[test]
    fn a_wrong_code_is_said_and_the_right_one_leads_on() {
        let mut sign_in = at_code(DEMO_EMAIL);
        assert!(!sign_in.submit_code("123456"));
        assert!(sign_in.is_wrong());
        assert!(!sign_in.submit_code("40821"), "too short");
        assert_eq!(sign_in.step(), Step::Code);
        assert!(sign_in.submit_code("408 217"));
        assert!(!sign_in.is_wrong());
        assert_eq!(sign_in.step(), Step::Unlock);
    }

    #[test]
    fn a_new_code_takes_the_error_away() {
        let mut sign_in = at_code(DEMO_EMAIL);
        sign_in.submit_code("111111");
        sign_in.tick(30);
        sign_in.resend();
        assert!(!sign_in.is_wrong());
    }

    #[test]
    fn another_address_is_the_first_computer_of_its_account() {
        let mut sign_in = at_code("olena.m@example.com");
        assert!(sign_in.submit_code("408217"));
        assert_eq!(sign_in.step(), Step::SetPassphrase);
    }

    #[test]
    fn the_passphrase_needs_twelve_characters_and_a_repeat() {
        let mut sign_in = at_code("olena.m@example.com");
        sign_in.submit_code("408217");
        assert!(!sign_in.set_passphrase("short one", "short one"));
        assert_eq!(sign_in.problem(), Some(PassphraseProblem::TooShort));
        assert_eq!(
            PassphraseProblem::TooShort.text(),
            "Use at least 12 characters"
        );
        assert!(!sign_in.set_passphrase("eleven chars", "eleven chaRs"));
        assert_eq!(sign_in.problem(), Some(PassphraseProblem::DoNotMatch));
        assert_eq!(PassphraseProblem::DoNotMatch.text(), "The two don't match");
        assert!(sign_in.set_passphrase("twelve chars", "twelve chars"));
        assert_eq!(sign_in.problem(), None);
        assert_eq!(sign_in.step(), Step::Recovery);
    }

    #[test]
    fn twelve_characters_are_counted_as_characters_not_bytes() {
        let mut sign_in = at_code("olena.m@example.com");
        sign_in.submit_code("408217");
        assert!(!sign_in.set_passphrase("zorya zorya", "zorya zorya"));
        assert!(sign_in.set_passphrase("зоря зоря зоря", "зоря зоря зоря"));
    }

    #[test]
    fn the_recovery_code_is_eight_groups_and_differs_each_time() {
        let code = RecoveryCode::generate();
        let groups = code.groups();
        assert_eq!(groups.len(), 8);
        for group in &groups {
            assert_eq!(group.len(), 4);
            assert!(group.bytes().all(|b| RecoveryCode::ALPHABET.contains(&b)));
        }
        assert_eq!(code.text().len(), 8 * 4 + 7);
        assert_ne!(code, RecoveryCode::generate());
    }

    #[test]
    fn syncing_starts_once_the_code_is_saved() {
        let mut sign_in = at_code("olena.m@example.com");
        sign_in.submit_code("408217");
        sign_in.set_passphrase("twelve chars", "twelve chars");
        assert!(!sign_in.finish_setup());
        assert!(!sign_in.has_copied_code());
        sign_in.set_copied_code();
        assert!(sign_in.has_copied_code());
        sign_in.set_saved_code(true);
        assert!(sign_in.has_saved_code());
        assert!(sign_in.finish_setup());
        let account = sign_in.account(NOW);
        assert_eq!(account.email, "olena.m@example.com");
        assert_eq!(account.computers.len(), 1);
        assert_eq!(account.computers[0].seen, None);
    }

    #[test]
    fn a_further_computer_opens_the_data_with_the_passphrase_or_the_recovery_code() {
        let mut sign_in = at_code(DEMO_EMAIL);
        sign_in.submit_code(DEMO_CODE);
        assert!(!sign_in.unlock("harbor lantern"));
        assert!(sign_in.is_wrong());
        assert!(sign_in.unlock(DEMO_PASSPHRASE));
        assert!(!sign_in.is_wrong());
        sign_in.use_recovery();
        assert_eq!(sign_in.step(), Step::UnlockWithRecovery);
        assert!(!sign_in.unlock_with_recovery("AAAA-BBBB"));
        assert!(sign_in.is_wrong());
        assert!(sign_in.unlock_with_recovery("k7qm 2xpd v9ht rc4n 8wjl zd3f 6bye m5ga"));
        let account = sign_in.account(NOW);
        assert_eq!(account.computers.len(), 2);
        assert_eq!(account.computers[1].name, "MacBook");
        assert_eq!(
            account.computers[1].seen,
            Some(datetime(2026, 12, 21, 8, 20, 0, 0))
        );
    }

    #[test]
    fn what_syncs_is_chosen_one_kind_at_a_time() {
        let mut account = Account::join("a@example.com", false, NOW);
        for data in Data::ALL {
            assert!(account.syncs(data), "{}", data.label());
        }
        account.toggle(Data::Passwords);
        assert!(!account.syncs(Data::Passwords));
        assert!(account.syncs(Data::Bookmarks));
        account.toggle(Data::Passwords);
        assert!(account.syncs(Data::Passwords));
        let ids: std::collections::HashSet<_> = Data::ALL.iter().map(|d| d.id()).collect();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn another_computer_can_be_removed_and_this_one_cannot() {
        let mut account = Account::join(DEMO_EMAIL, true, NOW);
        account.remove_computer(0);
        assert_eq!(account.computers.len(), 2);
        account.remove_computer(1);
        assert_eq!(account.computers.len(), 1);
        assert_eq!(account.computers[0].seen, None);
    }

    #[test]
    fn syncing_now_ends_a_failure_and_sets_the_time() {
        let mut account = Account::join(DEMO_EMAIL, true, datetime(2026, 12, 21, 11, 0, 0, 0));
        account.failed = true;
        account.sync_now(NOW);
        assert!(!account.failed);
        assert_eq!(account.synced, Some(NOW));
    }
}
