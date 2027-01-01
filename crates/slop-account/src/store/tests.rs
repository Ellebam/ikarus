use super::*;
use std::collections::BTreeSet;

const T0: i64 = 1_800_000_000_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
const VERIFIER: &str = "a-verifier-that-only-the-computer-knows";

struct Bench {
    _home: tempfile::TempDir,
    store: Store,
}

fn bench() -> Bench {
    let home = tempfile::tempdir().unwrap();
    let mut store = Store::open(&home.path().join("account.db")).unwrap();
    // These tests stop no process, so they need not wait for the disk.
    store.0.pragma_update(None, "synchronous", "OFF").unwrap();
    store.allow("ann@example.invalid", T0).unwrap();
    store.allow("ben@example.invalid", T0).unwrap();
    Bench { _home: home, store }
}

fn asked(address: &str) -> NewRequest {
    NewRequest {
        challenge: challenge(VERIFIER),
        state: "state".into(),
        nonce: "nonce".into(),
        profile: "local".into(),
        label: "box".into(),
        platform: "linux".into(),
        address: address.into(),
    }
}

impl Bench {
    fn started(&mut self, now: i64) -> Started {
        match self.store.start(now, &asked("192.0.2.1")).unwrap() {
            Start::New(started) => started,
            other => panic!("{other:?}"),
        }
    }

    fn approved_code(&mut self, login: &str, now: i64) -> (Started, String) {
        let started = self.started(now);
        assert!(self.store.answer(now, login, &started.id, true).unwrap());
        let code = self.code(&started, now);
        (started, code)
    }

    fn code(&mut self, started: &Started, now: i64) -> String {
        match self.store.poll(now, &started.id, &started.claim).unwrap() {
            Poll::Approved(code) => code,
            other => panic!("{other:?}"),
        }
    }

    fn sign_in(&mut self, login: &str, machine: Option<&str>, now: i64) -> Session {
        let (_, code) = self.approved_code(login, now);
        let exchange = exchange(&code, machine);
        self.store
            .exchange(now, &exchange)
            .unwrap()
            .expect("a session")
    }

    fn renew(&mut self, pass: &str, now: i64) -> Option<Session> {
        self.store.renew(now, pass, None).unwrap().ok()
    }

    fn enters(&mut self, pass: &str, now: i64) -> bool {
        self.store.enter(now, pass).unwrap().is_ok()
    }

    fn live(&self) -> usize {
        self.store
            .show()
            .unwrap()
            .iter()
            .map(|a| a.computers.len())
            .sum()
    }
}

fn exchange(code: &str, machine: Option<&str>) -> Exchange {
    Exchange {
        code: code.into(),
        verifier: VERIFIER.into(),
        state: "state".into(),
        nonce: "nonce".into(),
        profile: "local".into(),
        machine: machine.map(Into::into),
        computer_key: Some("key-1".into()),
    }
}

#[test]
fn a_code_needs_a_yes_and_works_once() {
    let mut b = bench();
    let started = b.started(T0);
    let poll = |b: &mut Bench, at| b.store.poll(at, &started.id, &started.claim).unwrap();
    assert!(matches!(poll(&mut b, T0), Poll::Pending));
    assert!(
        b.store
            .answer(T0, "ann@example.invalid", &started.id, true)
            .unwrap()
    );
    let first = b.code(&started, T0);
    let second = b.code(&started, T0 + 1);
    // A lost answer is asked again. Only the newest code counts.
    assert!(
        b.store
            .exchange(T0 + 2, &exchange(&first, None))
            .unwrap()
            .is_none()
    );
    assert!(
        b.store
            .exchange(T0 + 2, &exchange(&second, None))
            .unwrap()
            .is_some()
    );
    assert!(
        b.store
            .exchange(T0 + 3, &exchange(&second, None))
            .unwrap()
            .is_none()
    );
    assert!(matches!(poll(&mut b, T0 + 4), Poll::Expired));
    assert_eq!(b.live(), 1);
}

#[test]
fn a_code_is_bound_to_everything_the_computer_told() {
    let mut b = bench();
    let (_, code) = b.approved_code("ann@example.invalid", T0);
    type Change = fn(&mut Exchange);
    let changes: [(&str, Change); 5] = [
        ("verifier", |e| e.verifier = "another".into()),
        ("state", |e| e.state = "another".into()),
        ("nonce", |e| e.nonce = "another".into()),
        ("profile", |e| e.profile = "another".into()),
        ("code", |e| e.code = "another".into()),
    ];
    for (name, change) in changes {
        let mut wrong = exchange(&code, None);
        change(&mut wrong);
        assert!(b.store.exchange(T0, &wrong).unwrap().is_none(), "{name}");
    }
    assert!(
        b.store
            .exchange(T0, &exchange(&code, None))
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_code_ends_after_five_minutes_and_never_outlives_its_request() {
    let mut b = bench();
    let (started, code) = b.approved_code("ann@example.invalid", T0);
    assert!(
        b.store
            .exchange(T0 + 5 * MINUTE, &exchange(&code, None))
            .unwrap()
            .is_none()
    );
    let (_, code) = b.approved_code("ann@example.invalid", T0);
    let at = T0 + 5 * MINUTE - 1;
    assert!(
        b.store
            .exchange(at, &exchange(&code, None))
            .unwrap()
            .is_some()
    );
    let late = b.code(&started, T0 + 10 * MINUTE - 1);
    assert!(
        b.store
            .exchange(T0 + 10 * MINUTE, &exchange(&late, None))
            .unwrap()
            .is_none()
    );
    let poll = b
        .store
        .poll(T0 + 10 * MINUTE, &started.id, &started.claim)
        .unwrap();
    assert!(matches!(poll, Poll::Expired));
    let waiting = b.started(T0);
    let mut poll = |at| b.store.poll(at, &waiting.id, &waiting.claim).unwrap();
    assert!(matches!(poll(T0 + 10 * MINUTE - 1), Poll::Pending));
    assert!(matches!(poll(T0 + 10 * MINUTE), Poll::Expired));
}

#[test]
fn a_yes_counts_once_and_not_after_the_end() {
    let mut b = bench();
    let ann = "ann@example.invalid";
    let started = b.started(T0);
    assert!(
        !b.store
            .answer(T0, "eve@example.invalid", &started.id, true)
            .unwrap()
    );
    assert!(
        !b.store
            .answer(T0 + 10 * MINUTE, ann, &started.id, true)
            .unwrap()
    );
    assert!(b.store.answer(T0, ann, &started.id, false).unwrap());
    assert!(!b.store.answer(T0, ann, &started.id, true).unwrap());
    let poll = b.store.poll(T0, &started.id, &started.claim).unwrap();
    assert!(matches!(poll, Poll::Denied));

    let stopped = b.started(T0);
    assert!(b.store.close(&stopped.id, &stopped.claim).unwrap());
    assert!(!b.store.answer(T0, ann, &stopped.id, true).unwrap());
}

#[test]
fn a_stop_kills_a_code_that_nobody_used() {
    let mut b = bench();
    let (started, code) = b.approved_code("ann@example.invalid", T0);
    assert!(!b.store.close(&started.id, "wrong claim").unwrap());
    assert!(b.store.close(&started.id, &started.claim).unwrap());
    assert!(
        b.store
            .exchange(T0, &exchange(&code, None))
            .unwrap()
            .is_none()
    );
    let poll = b.store.poll(T0, &started.id, "wrong claim").unwrap();
    assert!(matches!(poll, Poll::Unknown));
}

#[test]
fn a_page_finds_a_request_only_by_its_code_while_it_waits() {
    let mut b = bench();
    let started = b.started(T0);
    let found = b
        .store
        .look(T0 + MINUTE, &started.user_code)
        .unwrap()
        .unwrap();
    assert_eq!(
        (found.id.as_str(), found.label.as_str()),
        (started.id.as_str(), "box")
    );
    assert!(b.store.look(T0, "AAAA-AAAA").unwrap().is_none());
    assert!(
        b.store
            .look(T0 + 10 * MINUTE, &started.user_code)
            .unwrap()
            .is_none()
    );
    b.store
        .answer(T0, "ann@example.invalid", &started.id, true)
        .unwrap();
    assert!(b.store.look(T0, &started.user_code).unwrap().is_none());
}

#[test]
fn one_address_cannot_start_without_end() {
    let mut b = bench();
    let start = |b: &mut Bench, at, address: &str| b.store.start(at, &asked(address)).unwrap();
    for _ in 0..5 {
        b.started(T0);
    }
    assert!(matches!(start(&mut b, T0, "192.0.2.1"), Start::Limited));
    assert!(matches!(start(&mut b, T0, "192.0.2.2"), Start::New(_)));
    // Stopped requests still count for ten minutes, up to twenty.
    for _ in 0..20 {
        let Start::New(s) = start(&mut b, T0, "192.0.2.3") else {
            panic!()
        };
        b.store.close(&s.id, &s.claim).unwrap();
    }
    assert!(matches!(start(&mut b, T0, "192.0.2.3"), Start::Limited));
    assert!(matches!(
        start(&mut b, T0 + 10 * MINUTE, "192.0.2.3"),
        Start::New(_)
    ));
}

#[test]
fn many_addresses_fill_the_list_only_for_ten_minutes() {
    let mut b = bench();
    for i in 0..1000 {
        let address = format!("192.0.2.{}", i / 5);
        assert!(
            matches!(b.store.start(T0, &asked(&address)).unwrap(), Start::New(_)),
            "{i}"
        );
    }
    assert!(matches!(
        b.store.start(T0, &asked("192.0.2.250")).unwrap(),
        Start::Full
    ));
    let later = b
        .store
        .start(T0 + 10 * MINUTE, &asked("192.0.2.250"))
        .unwrap();
    assert!(matches!(later, Start::New(_)));
    b.started(T0 + 20 * MINUTE);
    let count = "SELECT count(*) FROM requests";
    let kept: i64 = b.store.0.query_row(count, [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 2, "ended requests do not pile up");
}

#[test]
fn a_typed_code_uses_all_its_signs() {
    let codes: String = (0..200).map(|_| user_code().unwrap()).collect();
    let signs: BTreeSet<char> = codes.chars().collect();
    assert_eq!(signs.len(), 33, "32 signs and the line between them");
}

#[test]
fn a_pass_is_renewed_and_the_old_access_pass_only_stops() {
    let mut b = bench();
    let old = b.sign_in("ann@example.invalid", None, T0);
    assert!(b.enters(&old.access, T0));
    assert!(!b.enters(&old.refresh, T0), "a renewal pass opens nothing");
    assert!(
        b.renew(&old.access, T0).is_none(),
        "an access pass renews nothing"
    );
    let new = b.renew(&old.refresh, T0 + 59 * MINUTE).unwrap();
    // A call that was under way with the old access pass must not end the sign-in.
    assert!(!b.enters(&old.access, T0 + 59 * MINUTE));
    assert!(b.enters(&new.access, T0 + 59 * MINUTE));
    assert!(!b.enters(&new.access, T0 + 119 * MINUTE), "one hour");
    assert_eq!(new.expires, T0 + 119 * MINUTE);
}

#[test]
fn a_lost_answer_is_repaired_for_five_minutes() {
    for (after, fine) in [
        (5 * MINUTE, true),
        (5 * MINUTE + 1, false),
        (-5 * MINUTE, true),
        (-5 * MINUTE - 1, false),
    ] {
        let mut b = bench();
        let old = b.sign_in("ann@example.invalid", None, T0);
        b.renew(&old.refresh, T0).unwrap();
        assert_eq!(b.renew(&old.refresh, T0 + after).is_some(), fine, "{after}");
        assert_eq!(b.live(), usize::from(fine), "{after}");
    }
}

#[test]
fn several_lost_answers_do_not_move_the_five_minutes() {
    let mut b = bench();
    let old = b.sign_in("ann@example.invalid", None, T0);
    b.renew(&old.refresh, T0).unwrap();
    b.renew(&old.refresh, T0 + 2 * MINUTE).unwrap();
    let last = b.renew(&old.refresh, T0 + 4 * MINUTE).unwrap();
    assert!(b.enters(&last.access, T0 + 4 * MINUTE));
    let mut c = bench();
    let old = c.sign_in("ann@example.invalid", None, T0);
    c.renew(&old.refresh, T0).unwrap();
    c.renew(&old.refresh, T0 + 4 * MINUTE).unwrap();
    assert!(c.renew(&old.refresh, T0 + 6 * MINUTE).is_none());
    assert_eq!(c.live(), 0);
}

#[test]
fn an_old_pass_ends_everything_once_the_new_one_was_used() {
    type Use = fn(&mut Bench, &Session);
    let uses: [(&str, Use); 2] = [
        ("access", |b, s| assert!(b.enters(&s.access, T0 + 1))),
        ("refresh", |b, s| {
            assert!(b.renew(&s.refresh, T0 + 1).is_some())
        }),
    ];
    for (name, used) in uses {
        let mut b = bench();
        let old = b.sign_in("ann@example.invalid", None, T0);
        let new = b.renew(&old.refresh, T0).unwrap();
        used(&mut b, &new);
        assert!(b.renew(&old.refresh, T0 + 2).is_none(), "{name}");
        assert!(!b.enters(&new.access, T0 + 3), "{name}");
        assert!(b.renew(&new.refresh, T0 + 3).is_none(), "{name}");
        assert_eq!(b.live(), 0, "{name}");
    }
}

#[test]
fn a_replaced_pass_is_a_trap() {
    for access in [true, false] {
        let mut b = bench();
        let old = b.sign_in("ann@example.invalid", None, T0);
        let thief = b.renew(&old.refresh, T0).unwrap();
        let honest = b.renew(&old.refresh, T0 + 1).unwrap();
        assert!(b.enters(&honest.access, T0 + 2));
        if access {
            // Also long after the hour of the pass.
            assert!(!b.enters(&thief.access, T0 + DAY));
        } else {
            assert!(b.renew(&thief.refresh, T0 + 3).is_none());
        }
        assert_eq!(b.live(), 0, "access {access}");
    }
}

#[test]
fn thirty_days_start_again_with_each_renewal() {
    let mut b = bench();
    let first = b.sign_in("ann@example.invalid", None, T0);
    let second = b.renew(&first.refresh, T0 + 30 * DAY - 1).unwrap();
    let third = b.renew(&second.refresh, T0 + 59 * DAY).unwrap();
    assert!(b.renew(&third.refresh, T0 + 89 * DAY).is_none());
    assert_eq!(b.live(), 0);
}

#[test]
fn a_sign_out_needs_only_a_renewal_pass_of_the_sign_in() {
    let mut b = bench();
    let ann = b.sign_in("ann@example.invalid", Some("m1"), T0);
    let ben = b.sign_in("ben@example.invalid", Some("m2"), T0);
    assert!(
        !b.store
            .sign_out(T0, &ann.refresh, Some(&ben.access))
            .unwrap()
    );
    assert_eq!(b.live(), 2);
    let newer = b.renew(&ann.refresh, T0 + 1).unwrap();
    assert!(
        b.store
            .sign_out(T0 + 2, &ann.refresh, Some(&ann.access))
            .unwrap()
    );
    assert!(!b.enters(&newer.access, T0 + 2));
    assert!(b.enters(&ben.access, T0 + 2));
    assert!(b.store.sign_out(T0 + 3, "unknown", None).unwrap());
    // Orca sends its access pass along, which is mostly valid and may be an old one of another sign-in.
    let own = b.sign_in("ann@example.invalid", Some("m1"), T0 + 4);
    assert!(
        b.store
            .sign_out(T0 + 5, &own.refresh, Some(&own.access))
            .unwrap()
    );
    let own = b.sign_in("ann@example.invalid", Some("m1"), T0 + 6);
    let end = T0 + 60 * MINUTE;
    assert!(
        b.store
            .sign_out(end, &own.refresh, Some(&ben.access))
            .unwrap()
    );
    assert_eq!(b.live(), 1);
    assert!(b.store.sign_out(T0 + DAY, &ben.refresh, None).unwrap());
    assert_eq!(b.live(), 0);
}

#[test]
fn a_removed_account_is_out_at_once_and_keeps_its_number() {
    let mut b = bench();
    let ann = b.sign_in("ann@example.invalid", None, T0);
    let ben = b.sign_in("ben@example.invalid", None, T0);
    let (_, code) = b.approved_code("ann@example.invalid", T0);
    let waiting = b.started(T0);
    assert!(b.store.remove("ANN@example.invalid").unwrap());
    assert!(!b.store.remove("nobody@example.invalid").unwrap());
    assert!(!b.enters(&ann.access, T0));
    assert!(b.renew(&ann.refresh, T0).is_none());
    assert!(
        b.store
            .exchange(T0, &exchange(&code, None))
            .unwrap()
            .is_none()
    );
    assert!(
        !b.store
            .answer(T0, "ann@example.invalid", &waiting.id, true)
            .unwrap()
    );
    assert!(b.store.member("ann@example.invalid").unwrap().is_none());
    assert!(b.enters(&ben.access, T0));
    b.store.allow("ann@example.invalid", T0).unwrap();
    assert!(!b.enters(&ann.access, T0));
    assert_eq!(
        b.sign_in("ann@example.invalid", None, T0).account.id,
        ann.account.id
    );
}

#[test]
fn the_list_is_asked_in_every_call_even_when_rows_were_left() {
    let mut b = bench();
    let ann = b.sign_in("ann@example.invalid", None, T0);
    let (_, code) = b.approved_code("ann@example.invalid", T0);
    b.store
        .0
        .execute("UPDATE accounts SET allowed = 0", [])
        .unwrap();
    assert!(!b.enters(&ann.access, T0));
    assert!(b.renew(&ann.refresh, T0).is_none());
    assert!(
        b.store
            .exchange(T0, &exchange(&code, None))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_computer_has_one_sign_in_per_account() {
    let mut b = bench();
    let first = b.sign_in("ann@example.invalid", Some("m1"), T0);
    let other = b.sign_in("ben@example.invalid", Some("m1"), T0);
    let unnamed = b.sign_in("ann@example.invalid", None, T0);
    let second = b.sign_in("ann@example.invalid", Some("m1"), T0 + 1);
    b.sign_in("ann@example.invalid", None, T0 + 1);
    let second_profile = {
        let mut ask = asked("192.0.2.9");
        ask.profile = "work".into();
        let Start::New(started) = b.store.start(T0 + 1, &ask).unwrap() else {
            panic!()
        };
        let ann = "ann@example.invalid";
        assert!(b.store.answer(T0 + 1, ann, &started.id, true).unwrap());
        let mut ask = exchange(&b.code(&started, T0 + 1), Some("m1"));
        ask.profile = "work".into();
        b.store.exchange(T0 + 1, &ask).unwrap().unwrap()
    };
    assert!(!b.enters(&first.access, T0 + 2));
    for kept in [&other, &unnamed, &second, &second_profile] {
        assert!(b.enters(&kept.access, T0 + 2));
    }
}

#[test]
fn a_renewal_keeps_or_changes_the_key_of_the_computer() {
    let mut b = bench();
    let old = b.sign_in("ann@example.invalid", None, T0);
    let key =
        |b: &mut Bench, s: &Session| b.store.enter(T0, &s.access).unwrap().unwrap().computer_key;
    let kept = b.renew(&old.refresh, T0).unwrap();
    assert_eq!(key(&mut b, &kept).as_deref(), Some("key-1"));
    b.store
        .renew(T0, &kept.refresh, Some("lost"))
        .unwrap()
        .unwrap();
    let told = b
        .store
        .renew(T0, &kept.refresh, Some("key-2"))
        .unwrap()
        .unwrap();
    assert_eq!(key(&mut b, &told).as_deref(), Some("key-2"));
}

#[test]
fn no_pass_code_or_claim_lies_readable_in_the_file() {
    let mut b = bench();
    let (started, code) = b.approved_code("ann@example.invalid", T0);
    let s = b
        .store
        .exchange(T0, &exchange(&code, None))
        .unwrap()
        .unwrap();
    let newer = b.renew(&s.refresh, T0).unwrap();
    let mut bytes = Vec::new();
    for entry in std::fs::read_dir(b._home.path()).unwrap() {
        bytes.extend(std::fs::read(entry.unwrap().path()).unwrap());
    }
    let holds = |text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(holds(&started.id), "the search finds what is there");
    for secret in [
        &started.claim,
        &code,
        &s.access,
        &s.refresh,
        &newer.access,
        &newer.refresh,
    ] {
        assert!(!holds(secret));
    }
}
