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
    for login in ["ann@example.invalid", "ben@example.invalid"] {
        let account = store.connect(&Name::network(login), None, T0).unwrap();
        store.allow(&account).unwrap();
    }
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
        assert_eq!(
            self.store
                .answer(now, &Name::network(login), None, &started.id, true)
                .unwrap(),
            Answer::Counted
        );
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
        self.store.renew(now, pass, None, |_| true).unwrap().ok()
    }

    fn enters(&mut self, pass: &str, now: i64) -> bool {
        self.store.enter(now, pass).unwrap().is_ok()
    }

    fn signs_out(
        &mut self,
        now: i64,
        refresh: &str,
        access: Option<&str>,
    ) -> std::result::Result<Option<String>, Refusal> {
        self.store.sign_out(now, refresh, access).unwrap()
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
    assert_eq!(
        b.store
            .answer(
                T0,
                &Name::network("ann@example.invalid"),
                None,
                &started.id,
                true
            )
            .unwrap(),
        Answer::Counted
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
    assert_eq!(
        b.store
            .answer(
                T0,
                &Name::network("eve@example.invalid"),
                None,
                &started.id,
                true
            )
            .unwrap(),
        Answer::Over
    );
    assert_eq!(
        b.store
            .answer(
                T0 + 10 * MINUTE,
                &Name::network(ann),
                None,
                &started.id,
                true
            )
            .unwrap(),
        Answer::Over
    );
    assert_eq!(
        b.store
            .answer(T0, &Name::network(ann), None, &started.id, false)
            .unwrap(),
        Answer::Counted
    );
    assert_eq!(
        b.store
            .answer(T0, &Name::network(ann), None, &started.id, true)
            .unwrap(),
        Answer::Over
    );
    let poll = b.store.poll(T0, &started.id, &started.claim).unwrap();
    assert!(matches!(poll, Poll::Denied));

    let stopped = b.started(T0);
    assert!(b.store.close(&stopped.id, &stopped.claim).unwrap());
    assert_eq!(
        b.store
            .answer(T0, &Name::network(ann), None, &stopped.id, true)
            .unwrap(),
        Answer::Over
    );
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
    assert_eq!(started.id.len(), NUMBER);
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
        .answer(
            T0,
            &Name::network("ann@example.invalid"),
            None,
            &started.id,
            true,
        )
        .unwrap();
    assert!(b.store.look(T0, &started.user_code).unwrap().is_none());
}

#[test]
fn an_ended_request_is_over_also_for_two_different_people() {
    let mut b = bench();
    let (ann, other) = (
        Name::network("ann@example.invalid"),
        Name::signin("https://p.example.invalid", "x"),
    );
    let started = b.started(T0);
    let mut says = |at| {
        b.store
            .answer(at, &ann, Some(&other), &started.id, true)
            .unwrap()
    };
    assert!(matches!(says(T0), Answer::NotTheSame));
    assert!(matches!(says(T0 + 10 * MINUTE), Answer::Over));
    assert!(b.store.waits(T0, &started.id).unwrap());
    assert!(!b.store.waits(T0 + 10 * MINUTE, &started.id).unwrap());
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
fn stopped_requests_leave_the_places_to_others_up_to_an_end() {
    let mut b = bench();
    for i in 0..1000 {
        let address = format!("198.51.100.{}", i / 20);
        let Start::New(s) = b.store.start(T0, &asked(&address)).unwrap() else {
            panic!("{i}")
        };
        b.store.close(&s.id, &s.claim).unwrap();
    }
    b.started(T0);
    // The file must not grow without end either.
    let more = "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 8999)
         INSERT INTO requests SELECT 'x' || i, x'', 'x' || i, '', '', '', '', '', '', '', created,
                expires, 'closed', NULL, NULL, NULL
         FROM n, (SELECT created, expires FROM requests LIMIT 1)";
    assert_eq!(b.store.0.execute(more, []).unwrap(), 8999);
    let start = |b: &mut Bench, at| b.store.start(at, &asked("192.0.2.251")).unwrap();
    assert!(matches!(start(&mut b, T0), Start::Full));
    assert!(matches!(start(&mut b, T0 + 10 * MINUTE), Start::New(_)));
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
    assert!(b.signs_out(T0, &ann.refresh, Some(&ben.access)).is_err());
    assert_eq!(b.live(), 2);
    let newer = b.renew(&ann.refresh, T0 + 1).unwrap();
    let done = b.signs_out(T0 + 2, &ann.refresh, Some(&ann.access));
    assert_eq!(done.unwrap(), Some(ann.signin));
    assert!(!b.enters(&newer.access, T0 + 2));
    assert!(b.enters(&ben.access, T0 + 2));
    assert_eq!(b.signs_out(T0 + 3, "unknown", None).unwrap(), None);
    // Orca sends its access pass along, which is mostly valid and may be an old one of another sign-in.
    let own = b.sign_in("ann@example.invalid", Some("m1"), T0 + 4);
    assert!(b.signs_out(T0 + 5, &own.refresh, Some(&own.access)).is_ok());
    let own = b.sign_in("ann@example.invalid", Some("m1"), T0 + 6);
    let end = T0 + 60 * MINUTE;
    assert!(b.signs_out(end, &own.refresh, Some(&ben.access)).is_ok());
    assert_eq!(b.live(), 1);
    assert!(b.signs_out(T0 + DAY, &ben.refresh, None).is_ok());
    assert_eq!(b.live(), 0);
}

#[test]
fn a_sign_out_with_an_old_pass_or_a_trap_tells_of_the_theft() {
    for trap_beside in [false, true] {
        let mut b = bench();
        let old = b.sign_in("ann@example.invalid", None, T0);
        let thief = b.renew(&old.refresh, T0).unwrap();
        let honest = b.renew(&old.refresh, T0 + 1).unwrap();
        assert!(b.enters(&honest.access, T0 + 2));
        let told = if trap_beside {
            b.signs_out(T0 + 3, "unknown", Some(&thief.access))
        } else {
            b.signs_out(T0 + 3, &old.refresh, None)
        };
        assert!(
            matches!(&told, Err(Refusal::Ended(signin)) if *signin == old.signin),
            "trap beside {trap_beside}: {told:?}"
        );
        assert_eq!(b.live(), 0, "trap beside {trap_beside}");
    }
}

#[test]
fn a_limit_stops_a_renewal_but_never_hides_a_theft() {
    let mut b = bench();
    let old = b.sign_in("ann@example.invalid", None, T0);
    let mut limited = |pass: &str, at| b.store.renew(at, pass, None, |_| false).unwrap();
    assert!(matches!(limited(&old.refresh, T0), Err(Refusal::TooOften)));
    let new = b.renew(&old.refresh, T0).expect("nothing was spent");
    assert!(b.enters(&new.access, T0 + 1));
    let mut limited = |pass: &str, at| b.store.renew(at, pass, None, |_| false).unwrap();
    assert!(matches!(
        limited(&old.refresh, T0 + 2),
        Err(Refusal::Ended(_))
    ));
    assert_eq!(b.live(), 0);
}

#[test]
fn old_passes_stay_traps_for_another_thirty_days_and_then_go() {
    for (day, known) in [(59, true), (61, false)] {
        let mut b = bench();
        let first = b.sign_in("ann@example.invalid", None, T0);
        let mut newest = first.refresh.clone();
        for n in 1..=day {
            newest = b.renew(&newest, T0 + n * DAY).unwrap().refresh;
        }
        assert!(b.renew(&first.refresh, T0 + day * DAY).is_none());
        assert_eq!(b.live(), usize::from(!known), "day {day}");
    }
    let mut b = bench();
    let mut newest = b.sign_in("ann@example.invalid", None, T0).refresh;
    for n in 1..=200 {
        newest = b.renew(&newest, T0 + n * DAY).unwrap().refresh;
    }
    let count = "SELECT count(*) FROM passes";
    let kept: i64 = b.store.0.query_row(count, [], |r| r.get(0)).unwrap();
    assert!(kept <= 62, "{kept} passes");
}

#[test]
fn a_removed_account_is_out_at_once_and_keeps_its_number() {
    let mut b = bench();
    let ann = b.sign_in("ann@example.invalid", None, T0);
    let ben = b.sign_in("ben@example.invalid", None, T0);
    let (_, code) = b.approved_code("ann@example.invalid", T0);
    let waiting = b.started(T0);
    b.store.remove("ANN@example.invalid").unwrap();
    assert!(b.store.remove("nobody@example.invalid").is_err());
    assert!(!b.enters(&ann.access, T0));
    assert!(b.renew(&ann.refresh, T0).is_none());
    assert!(
        b.store
            .exchange(T0, &exchange(&code, None))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        b.store
            .answer(
                T0,
                &Name::network("ann@example.invalid"),
                None,
                &waiting.id,
                true
            )
            .unwrap(),
        Answer::Over
    );
    assert!(
        b.store
            .member(&Name::network("ann@example.invalid"))
            .unwrap()
            .is_none()
    );
    assert!(b.enters(&ben.access, T0));
    b.store.allow("ann@example.invalid").unwrap();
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
        assert_eq!(
            b.store
                .answer(T0 + 1, &Name::network(ann), None, &started.id, true)
                .unwrap(),
            Answer::Counted
        );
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
fn a_sign_in_stays_with_the_computer_that_was_confirmed() {
    let mut b = bench();
    let ann = "ann@example.invalid";
    let key =
        |b: &mut Bench, s: &Session| b.store.enter(T0, &s.access).unwrap().unwrap().computer_key;
    let tell = |b: &mut Bench, s: &Session, key| {
        b.store.renew(T0, &s.refresh, Some(key), |_| true).unwrap()
    };
    let old = b.sign_in(ann, None, T0);
    let silent = b.renew(&old.refresh, T0).unwrap();
    assert_eq!(key(&mut b, &silent).as_deref(), Some("key-1"));
    let same = tell(&mut b, &silent, "key-1").unwrap();
    assert!(matches!(
        tell(&mut b, &same, "key-of-a-thief"),
        Err(Refusal::Ended(_))
    ));
    assert_eq!(b.live(), 0);

    // Orca can load its key after the sign-in. The first one that it tells counts.
    let (_, code) = b.approved_code(ann, T0);
    let mut ask = exchange(&code, None);
    ask.computer_key = None;
    let bare = b.store.exchange(T0, &ask).unwrap().unwrap();
    assert_eq!(key(&mut b, &bare), None);
    let told = tell(&mut b, &bare, "key-2").unwrap();
    assert_eq!(key(&mut b, &told).as_deref(), Some("key-2"));
    assert!(tell(&mut b, &told, "key-3").is_err());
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

const ISSUER: &str = "https://project.example.invalid/auth/v1";

#[test]
fn a_new_account_may_do_nothing_until_it_is_allowed() {
    let mut b = bench();
    let eve = Name::network("eve@example.invalid");
    assert!(b.store.allow("eve@example.invalid").is_err(), "unknown");
    let account = b.store.connect(&eve, None, T0).unwrap();
    let waiting = b.started(T0);
    assert!(b.store.member(&eve).unwrap().is_none());
    assert_eq!(
        b.store.answer(T0, &eve, None, &waiting.id, true).unwrap(),
        Answer::Over
    );
    b.store.allow(&account).unwrap();
    assert_eq!(b.store.member(&eve).unwrap().unwrap().id, account);
    assert_eq!(
        b.store.answer(T0, &eve, None, &waiting.id, true).unwrap(),
        Answer::Counted
    );
}

#[test]
fn names_come_and_go_and_the_account_stays() {
    let mut b = bench();
    let ann = b.sign_in("ann@example.invalid", None, T0);
    let id = ann.account.id.clone();
    let other = Name::network("Ann@new.example.invalid");
    assert_eq!(b.store.connect(&other, Some(&id), T0 + 1).unwrap(), id);
    let found = b.store.member(&Name::network("ann@new.example.invalid"));
    let found = found.unwrap().unwrap();
    assert_eq!(found.id, id);
    assert_eq!(found.shown_as, "ann@example.invalid", "the first name");

    let first = Name::network("ann@example.invalid");
    b.store.disconnect(&first).unwrap();
    assert!(b.store.disconnect(&first).is_err());
    assert!(b.store.member(&first).unwrap().is_none());
    assert!(b.enters(&ann.access, T0), "only the name is gone");
    b.store.disconnect(&other).unwrap();
    let bare = b.store.enter(T0, &ann.access).unwrap().unwrap().account;
    assert_eq!((bare.shown_as, bare.id.clone()), (id.clone(), id.clone()));
    // Who gets the name later is somebody else.
    assert_ne!(b.store.connect(&first, None, T0).unwrap(), id);
}

#[test]
fn a_name_leads_to_one_account_and_an_issuer_keeps_it_apart() {
    let mut b = bench();
    let (ann, ben) = ("ann@example.invalid", "ben@example.invalid");
    let id = |b: &Bench, name: &Name| b.store.member(name).unwrap().map(|a| a.id);
    let anns = id(&b, &Name::network(ann)).unwrap();
    for to in [None, Some(ben)] {
        assert!(b.store.connect(&Name::network(ann), to, T0).is_err());
    }
    assert_eq!(id(&b, &Name::network(ann)), Some(anns.clone()));
    // Somebody at a sign-in service who is called like ann is not ann.
    let same = Name::typed(Some(ISSUER), ann).unwrap();
    assert_eq!(id(&b, &same), None);
    b.store.connect(&same, Some(ben), T0).unwrap();
    assert_ne!(id(&b, &same), Some(anns.clone()));
    assert_eq!(id(&b, &Name::network(ann)), Some(anns));
    let elsewhere = Name::typed(Some("https://other.example.invalid/auth/v1"), ann).unwrap();
    assert_eq!(id(&b, &elsewhere), None);
    // The number there is taken letter by letter.
    let number = |n| Name::typed(Some(ISSUER), n).unwrap();
    b.store.connect(&number("AbC"), Some(ben), T0).unwrap();
    assert_eq!(id(&b, &number("abc")), None);
}

#[test]
fn a_name_that_nobody_could_have_is_not_taken() {
    for (issuer, name) in [
        (None, ""),
        (None, "ann and ben"),
        (None, "ann\n"),
        (Some(""), "1"),
        (Some("http://a/auth/v1"), "1"),
        (Some("https://a/auth/v1/"), "1"),
        (Some("https://a b"), "1"),
        (Some(ISSUER), ""),
    ] {
        assert!(Name::typed(issuer, name).is_err(), "{issuer:?} {name:?}");
    }
    assert!(Name::typed(None, &"a".repeat(201)).is_err());
    Name::typed(Some(ISSUER), "d0c1").unwrap();
}

#[test]
fn an_issuer_is_one_address_however_it_is_typed() {
    let typed = |issuer: &str| Name::typed(Some(issuer), "AbC");
    assert_eq!(
        typed("https://P.Example.invalid/auth/V1").unwrap(),
        Name::signin("https://p.example.invalid/auth/V1", "AbC")
    );
    typed("https://p.example.invalid:8443").unwrap();
    for wrong in [
        "https:///auth",
        "https://me:word@p.example.invalid",
        "https://p.example.invalid/auth?q=1",
        "https://p.example.invalid/auth#x",
        "https://p.example.invalid\\auth",
        "https://p.example.invalid//auth",
    ] {
        let told = typed(wrong).unwrap_err().to_string();
        assert!(!told.contains("word"), "{told}");
    }
}

#[test]
fn nothing_else_can_look_like_the_number_of_an_account() {
    let mut b = bench();
    let id = b.store.connect(&Name::network("eve"), None, T0).unwrap();
    for name in [id.clone(), id.to_ascii_uppercase()] {
        assert!(Name::typed(None, &name).is_err(), "{name}");
    }
    b.store.allow(&id.to_ascii_uppercase()).unwrap();
    assert!(b.store.member(&Name::network("eve")).unwrap().is_some());
}
