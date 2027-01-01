//! The second proof, against an invented project.

use super::{
    project::{KEY, Project},
    *,
};
use std::thread;

const LATER: &str = "Try later.";

impl Service {
    fn with(project: &Project) -> Self {
        let mut service = Self::prepared();
        service.more = words(&project.origin, KEY, project);
        service.start();
        for (login, number) in [(ANN, "number-of-ann"), (BEN, "number-of-ben")] {
            service.joins(project, login, number);
        }
        service
    }

    /// Connects a person of the project, whose mail address is the login with another ending.
    fn joins(&self, project: &Project, login: &str, number: &str) {
        project.person(&mail(login), number);
        let issuer = format!("{}/auth/v1", project.origin);
        self.done(&["connect", number, "--issuer", &issuer, "--account", login]);
    }

    fn newcomer(&self, project: &Project, login: &str) {
        self.done(&["connect", login]);
        self.done(&["allow", login]);
        self.joins(project, login, &format!("number-of-{login}"));
    }

    /// Types the code of the terminal and says yes. Gives the page that asks for a mail address.
    fn says_yes(&self, login: &str, request: &Value) -> Answer {
        let page = self.tap(login, text(request, "userCode"), "yes");
        assert_eq!(page.status, 200, "{}", page.body);
        assert!(page.body.contains("name=\"mail\""), "{}", page.body);
        page
    }

    fn mails(&self, login: &str, page: &Answer, mail: &str) -> Answer {
        let mail = mail.replace('@', "%40");
        self.page(login, "/mail", &format!("mail={mail}&form={}", form(page)))
    }

    fn proves(&self, login: &str, page: &Answer, code: &str) -> Answer {
        self.page(login, "/prove", &format!("code={code}&form={}", form(page)))
    }

    /// All steps up to the code of the mail.
    fn up_to_code(&self, login: &str, request: &Value, mail: &str) -> Answer {
        let page = self.mails(login, &self.says_yes(login, request), mail);
        assert_eq!(page.status, 200, "{}", page.body);
        page
    }

    fn state_of(&self, request: &Value) -> String {
        text(&self.poll(request), "status").into()
    }
}

fn mail(login: &str) -> String {
    login.replace("@example.invalid", "@mail.example.invalid")
}

fn words(origin: &str, key: &str, project: &Project) -> Vec<String> {
    let ca = project.home.path().join("ca.pem");
    [
        "--project",
        origin,
        "--project-key",
        key,
        "--project-ca",
        ca.to_str().unwrap(),
    ]
    .map(Into::into)
    .into()
}

#[test]
fn only_both_proofs_together_let_a_computer_in() {
    let project = Project::new();
    let s = Service::with(&project);
    let request = s.started();
    let page = s.says_yes(ANN, &request);
    assert_eq!(s.state_of(&request), "pending", "a yes alone is nothing");
    assert!(project.state().calls.is_empty(), "nobody was asked yet");
    let page = s.mails(ANN, &page, &mail(ANN));
    assert_eq!(s.state_of(&request), "pending");
    let done = s.proves(ANN, &page, &project.code(&mail(ANN)));
    assert_eq!(done.status, 200, "{}", done.body);
    let code = s.poll(&request);
    let session = s.post(&format!("{AUTH}/session"), None, &session_body(&code, "m1"));
    assert_eq!(session.json()["cloud"]["email"], ANN);
    project.empties();
    assert_eq!(
        project.state().calls,
        [
            "POST /auth/v1/otp",
            "POST /auth/v1/verify",
            "GET /auth/v1/.well-known/jwks.json",
            "POST /auth/v1/logout?scope=global"
        ]
    );
    // A no needs no second proof.
    let request = s.started();
    assert_eq!(s.tap(ANN, text(&request, "userCode"), "no").status, 200);
    assert_eq!(s.state_of(&request), "denied");

    // Nothing of all this lies in the log or in the database.
    let mut kept = s.log().into_bytes();
    for file in fs::read_dir(s.data()).unwrap().flatten() {
        kept.extend(fs::read(file.path()).unwrap());
    }
    let holds = |text: &str| kept.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(
        holds("confirmed") && holds("number-of-ann"),
        "the search works"
    );
    let secrets = project.state().secrets.clone();
    assert_eq!(secrets.len(), 3, "mail address, code and pass");
    for secret in secrets {
        assert!(!holds(&secret), "{secret}");
    }
}

#[test]
fn two_proofs_of_different_people_change_nothing() {
    let project = Project::new();
    let s = Service::with(&project);
    let tries = |login: &str, mail: &str| {
        let request = s.started();
        let page = s.up_to_code(login, &request, mail);
        let done = s.proves(login, &page, &project.code(mail));
        project.empties();
        (done, s.state_of(&request))
    };
    let (page, state) = tries(ANN, &mail(BEN));
    assert_eq!((page.status, &*state), (403, "pending"), "{}", page.body);
    assert!(page.body.contains("somebody else"), "{}", page.body);

    // A mail address decides nothing. Here somebody new has the one that is called like ann.
    project.person(ANN, "number-of-eve");
    let (page, state) = tries(ANN, ANN);
    assert_eq!((page.status, &*state), (403, "pending"), "{}", page.body);
    assert!(
        page.body.contains("number-of-eve"),
        "so it can be connected"
    );
    // And ben stays ben with a new address.
    project.person("new@mail.example.invalid", "number-of-ben");
    assert_eq!(tries(BEN, "new@mail.example.invalid").0.status, 200);

    // An account that was switched off meanwhile.
    let request = s.started();
    let page = s.up_to_code(BEN, &request, &mail(BEN));
    s.done(&["remove", BEN]);
    let code = project.code(&mail(BEN));
    assert_eq!(s.proves(BEN, &page, &code).status, 403);
    assert_eq!(s.state_of(&request), "pending");
}

#[test]
fn a_pass_that_does_not_hold_is_refused() {
    let project = Project::new();
    let s = Service::with(&project);
    let faults = [
        "", // The same steps with a good pass.
        "issuer",
        "issuer with a slash",
        "audience",
        "no audience",
        "key",
        "unknown key",
        "no key",
        "key of another kind",
        "key for encryption",
        "old",
        "endless",
        "not yet",
        "nobody",
        "secret key",
        "unsigned",
        "no signature",
        "changed",
    ];
    let login = |n: usize| format!("p{n}@example.invalid");
    for (n, fault) in faults.iter().enumerate() {
        s.newcomer(&project, &login(n));
        project.fault_for(&mail(&login(n)), fault);
    }
    thread::scope(|scope| {
        for (n, fault) in faults.into_iter().enumerate() {
            let (s, project) = (&s, &project);
            scope.spawn(move || {
                let login = login(n);
                // Few at a time, because the service calls out only a few times at once.
                thread::sleep(Duration::from_millis(400) * u32::try_from(n).unwrap());
                let request = s.sent_from(n);
                let page = s.up_to_code(&login, &request, &mail(&login));
                let done = s.proves(&login, &page, &project.code(&mail(&login)));
                let wanted = if fault.is_empty() {
                    (200, "approved")
                } else {
                    (403, "pending")
                };
                let got = (done.status, &*s.state_of(&request));
                assert_eq!(got, wanted, "{fault}: {}", done.body);
                assert_eq!(done.body.contains("does not hold"), !fault.is_empty());
            });
        }
    });
}

#[test]
fn a_project_that_is_away_keeps_only_new_computers_out() {
    let project = Project::new();
    let mut s = Service::with(&project);
    let request = s.started();
    let page = s.up_to_code(ANN, &request, &mail(ANN));
    let code = s.proves(ANN, &page, &project.code(&mail(ANN)));
    assert_eq!(code.status, 200);
    let body = session_body(&s.poll(&request), "m1");
    let session = s.post(&format!("{AUTH}/session"), None, &body).json();

    let elsewhere = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    elsewhere.set_nonblocking(true).unwrap();
    let moved = format!(
        "https://localhost:{}",
        elsewhere.local_addr().unwrap().port()
    );
    let moved: &'static str = moved.leak();
    let request = s.started();
    let mut page = s.says_yes(BEN, &request);
    for fault in ["broken", moved, "silent", "huge"] {
        project.state().fault = fault;
        let began = Instant::now();
        page = s.mails(BEN, &page, &mail(BEN));
        // What is not understood counts as sent here, and the code will be refused.
        assert_eq!(page.status, 503, "{fault} {} {}", page.body, s.log());
        assert!(page.body.contains(LATER), "{fault} {}", page.body);
        assert!(began.elapsed() < Duration::from_secs(12), "{fault}");
        assert_eq!(s.state_of(&request), "pending");
        assert_eq!(s.rights(&session).status, 200, "{fault}");
    }
    assert!(elsewhere.accept().is_err(), "no redirect is followed");

    // The code of the mail is there, and then the project goes away.
    project.state().fault = "";
    let mut page = s.mails(BEN, &page, &mail(BEN));
    assert_eq!(page.status, 200, "{}", page.body);
    // Only the silent call may have sent a mail, so it counts beside this one.
    let third = s.mails(BEN, &s.says_yes(BEN, &s.started()), &mail(BEN));
    assert_eq!(third.status, 429, "{}", third.body);
    for fault in ["broken", "odd", "silent"] {
        project.state().fault = fault;
        page = s.proves(BEN, &page, "730000");
        assert_eq!(
            page.status,
            if fault == "odd" { 403 } else { 503 },
            "{fault}"
        );
        assert_eq!(s.state_of(&request), "pending");
        if fault == "odd" {
            break;
        }
    }
    project.state().fault = "";

    // Nobody listens at all, also while the service starts.
    s.stop();
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let gone = format!("https://localhost:{}", free.local_addr().unwrap().port());
    drop(free);
    s.more = words(&gone, KEY, &project);
    s.start();
    let session = s.renew(&session).json();
    assert_eq!(s.relay_pass(&session, "m1").status, 200);
    let page = s.says_yes(BEN, &request);
    let page = s.mails(BEN, &page, &mail(BEN));
    assert_eq!(page.status, 503);
    assert!(page.body.contains(LATER));
}

#[test]
fn keys_that_cannot_be_read_mean_later_and_leave_nobody_signed_in() {
    let project = Project::new();
    let s = Service::with(&project);
    let request = s.started();
    let page = s.up_to_code(ANN, &request, &mail(ANN));
    project.state().fault = "no keys";
    let page = s.proves(ANN, &page, &project.code(&mail(ANN)));
    assert_eq!(page.status, 503, "{}", page.body);
    assert!(page.body.contains(LATER));
    project.empties();
    assert_eq!(s.state_of(&request), "pending");
    // The code is used up, so the page offers a new mail and that one leads on.
    project.state().fault = "";
    let page = s.mails(ANN, &page, &mail(ANN));
    assert_eq!(page.status, 200, "{}", page.body);
    let code = project.code(&mail(ANN));
    assert_eq!(s.proves(ANN, &page, &code).status, 200);
    assert_eq!(s.state_of(&request), "approved");
}

#[test]
fn an_old_page_of_an_ended_request_costs_no_mail_and_no_call() {
    let project = Project::new();
    let s = Service::with(&project);
    let refused = s.started();
    let (first, second) = (s.says_yes(ANN, &refused), s.says_yes(ANN, &refused));
    let typed = s.mails(ANN, &second, &mail(ANN));
    let code = project.code(&mail(ANN));
    let no = s.tap(BEN, text(&refused, "userCode"), "no");
    assert_eq!(no.status, 200);
    for page in [
        s.mails(ANN, &first, &mail(ANN)),
        s.proves(ANN, &typed, &code),
    ] {
        assert_eq!(page.status, 409);
        assert!(page.body.contains("This request is over"), "{}", page.body);
    }
    assert_eq!(project.state().calls.len(), 1, "only the first mail");
    // The second mail of this hour is still there.
    s.up_to_code(ANN, &s.started(), &mail(ANN));
}

#[test]
fn a_mistyped_address_is_shown_with_a_way_back() {
    let project = Project::new();
    let s = Service::with(&project);
    let request = s.started();
    let page = s.up_to_code(ANN, &request, "amn@mail.example.invalid");
    assert!(page.body.contains("<b>amn@mail.example.invalid</b>"));
    assert!(page.body.contains("<a href=\"/\">"), "{}", page.body);
    // Capitals are no other address.
    let page = s.up_to_code(ANN, &request, &mail(ANN).to_uppercase());
    let code = project.code(&mail(ANN));
    assert_eq!(s.proves(ANN, &page, &code).status, 200);
}

#[test]
fn a_silent_project_takes_no_place_from_the_others() {
    let project = Project::new();
    let s = Service::with(&project);
    let logins: Vec<_> = (0..9).map(|n| format!("p{n}@example.invalid")).collect();
    let pages: Vec<_> = logins
        .iter()
        .enumerate()
        .map(|(n, login)| {
            s.newcomer(&project, login);
            s.says_yes(login, &s.sent_from(n))
        })
        .collect();
    project.state().fault = "silent";
    thread::scope(|scope| {
        for (login, page) in logins.iter().zip(&pages).take(8) {
            let s = &s;
            scope.spawn(move || assert_eq!(s.mails(login, page, &mail(login)).status, 503));
        }
        let end = Instant::now() + Duration::from_secs(5);
        while project.state().calls.len() < 8 {
            assert!(Instant::now() < end, "eight calls wait");
            thread::sleep(Duration::from_millis(10));
        }
        let began = Instant::now();
        assert_eq!(s.opened(ANN).status, 200);
        assert!(began.elapsed() < Duration::from_secs(1), "the page answers");
        let ninth = s.mails(&logins[8], &pages[8], &mail(&logins[8]));
        assert_eq!(ninth.status, 503);
        assert!(began.elapsed() < Duration::from_secs(5), "nobody queues");
    });
    assert_eq!(project.state().calls.len(), 8, "no ninth call went out");
}

#[test]
fn nobody_floods_a_mailbox_and_the_page_tells_when_to_try_again() {
    let project = Project::new();
    let s = Service::with(&project);
    s.newcomer(&project, "dan@example.invalid");
    // Two for a request, whoever asks.
    let request = s.started();
    for login in [ANN, BEN] {
        s.up_to_code(login, &request, &mail(login));
    }
    let dan = "dan@example.invalid";
    let page = s.mails(dan, &s.says_yes(dan, &request), &mail(dan));
    assert_eq!(page.status, 429);
    assert!(
        page.body.contains("Start again in the terminal"),
        "{}",
        page.body
    );
    // Two in an hour for a person, also for addresses that nobody knows.
    let request = s.started();
    s.up_to_code(ANN, &request, "nobody@mail.example.invalid");
    let page = s.mails(ANN, &s.says_yes(ANN, &s.started()), &mail(ANN));
    assert_eq!(page.status, 429);
    assert!(
        page.body.contains("Try again in 60 minutes"),
        "{}",
        page.body
    );
    // Another name of the same account brings no more mails.
    let anna = "anna@example.invalid";
    s.done(&["connect", anna, "--account", ANN]);
    let page = s.mails(anna, &s.says_yes(anna, &s.started()), &mail(ANN));
    assert_eq!(page.status, 429);
    let sent = project.state().calls.len();
    assert_eq!(sent, 3, "the others never reached the project");
    // Somebody else still can.
    s.up_to_code(dan, &s.started(), &mail(dan));
}

#[test]
fn the_page_does_not_tell_which_address_is_known() {
    let project = Project::new();
    let s = Service::with(&project);
    project.person("stranger@mail.example.invalid", "number-of-a-stranger");
    let asks = |login: &str, mail: &str| {
        let page = s.says_yes(login, &s.started());
        let began = Instant::now();
        let page = s.mails(login, &page, mail);
        // The page shows what was typed, known or not.
        let bare = page.body.replace(&form(&page), "").replace(mail, "");
        let bare = bare.replace(login, "");
        (page.status, bare, began.elapsed().as_millis() / 1000)
    };
    let known = asks(ANN, &mail(ANN));
    assert_eq!((known.0, known.2), (200, 2));
    assert_eq!(asks(ANN, "nobody@mail.example.invalid"), known);
    assert_eq!(asks(BEN, "stranger@mail.example.invalid"), known);
    assert_eq!(project.state().people.len(), 3, "the page makes nobody");
    project.state().fault = "too many";
    assert_eq!(asks(BEN, &mail(BEN)), known);
    for odd in ["", "no-address", "a b@c", "a@b\r\nc"] {
        let page = s.mails(
            "ben@example.invalid",
            &s.says_yes(BEN, &s.sent_from(9)),
            &odd.replace(' ', "+").replace("\r\n", "%0D%0A"),
        );
        assert_eq!(page.status, 400, "{odd:?}");
    }
}

#[test]
fn a_mail_code_has_three_tries_and_then_the_request_ends() {
    let project = Project::new();
    let s = Service::with(&project);
    let request = s.started();
    let mut page = s.up_to_code(ANN, &request, &mail(ANN));
    let other = s.up_to_code(BEN, &request, &mail(BEN));
    for _ in 0..2 {
        page = s.proves(ANN, &page, "000000");
        assert_eq!(page.status, 403);
        assert!(page.body.contains("wrong or too old"), "{}", page.body);
    }
    // The tries belong to the request, so another page of it brings no new ones.
    let last = s.proves(BEN, &other, "000000");
    assert_eq!(last.status, 403);
    assert!(last.body.contains("This request is over"), "{}", last.body);
    assert_eq!(s.state_of(&request), "denied");
    let right = s.proves(ANN, &page, &project.code(&mail(ANN)));
    assert_eq!(right.status, 403);
    assert_eq!(s.state_of(&request), "denied");
    assert!(
        project.state().sessions.is_empty(),
        "nobody was asked again"
    );
}

#[test]
fn a_mail_code_counts_only_in_the_page_that_asked_for_it() {
    let project = Project::new();
    let s = Service::with(&project);
    let (mine, his) = (s.started(), s.started());
    let page = s.up_to_code(ANN, &mine, &mail(ANN));
    let code = project.code(&mail(ANN));
    // Without a form, with one for something else, and as another person.
    let bare = s.page(ANN, "/prove", &format!("code={code}"));
    assert_eq!(bare.status, 403);
    assert_eq!(s.proves(ANN, &s.opened(ANN), &code).status, 403);
    assert_eq!(s.proves(ANN, &s.says_yes(ANN, &his), &code).status, 403);
    assert_eq!(s.proves(BEN, &page, &code).status, 403);
    assert_eq!(s.proves(ANN, &page, &code).status, 403, "the form is spent");
    // Another page sends a form of ben with his code through the browser of ann.
    let pushed = s.up_to_code(BEN, &his, &mail(BEN));
    let fields = format!("code={}&form={}", project.code(&mail(BEN)), form(&pushed));
    assert_eq!(s.page(ANN, "/prove", &fields).status, 403);
    for (path, fields) in [("/mail", "mail=a%40b"), ("/prove", &*fields)] {
        for origin in ["https://evil.example", "null"] {
            let headers = [
                ("host", "private.example.invalid"),
                ("origin", origin),
                ("tailscale-user-login", ANN),
            ];
            let answer = s.send("private", &format!("POST {path}"), &headers, fields);
            assert_eq!(answer.status, 403);
        }
        let link = [
            ("host", "private.example.invalid"),
            ("tailscale-user-login", ANN),
        ];
        let link = s.send("private", &format!("GET {path}?{fields}"), &link, "");
        assert_eq!(link.status, 404);
    }
    for request in [&mine, &his] {
        assert_eq!(s.state_of(request), "pending");
    }
    assert_eq!(project.state().calls.len(), 2, "two mails and no code");
}

#[test]
fn who_hangs_up_is_signed_out_at_the_project_all_the_same() {
    let project = Project::new();
    let s = Service::with(&project);
    let page = s.up_to_code(ANN, &s.started(), &mail(ANN));
    project.state().fault = "slow";
    let fields = format!("code={}&form={}", project.code(&mail(ANN)), form(&page));
    let mut stream = UnixStream::connect(s.socket("private")).unwrap();
    let call = format!(
        "POST /prove HTTP/1.1\r\nhost: private.example.invalid\r\norigin: {PAGE}\r\n\
         tailscale-user-login: {ANN}\r\ncontent-length: {}\r\n\r\n{fields}",
        fields.len()
    );
    stream.write_all(call.as_bytes()).unwrap();
    thread::sleep(Duration::from_millis(500));
    drop(stream);
    let end = Instant::now() + Duration::from_secs(8);
    while !project.state().calls.iter().any(|c| c.contains("logout")) {
        assert!(Instant::now() < end, "{:?}", project.state().calls);
        thread::sleep(Duration::from_millis(20));
    }
    project.empties();
}

#[test]
fn a_sign_out_is_tried_again() {
    let project = Project::new();
    let s = Service::with(&project);
    let page = s.up_to_code(ANN, &s.started(), &mail(ANN));
    project.state().fault = "stuck once";
    assert_eq!(s.proves(ANN, &page, &project.code(&mail(ANN))).status, 200);
    project.empties();
}

#[test]
fn a_project_is_set_completely_or_not_at_all() {
    let project = Project::new();
    let mut s = Service::prepared();
    let secret = "sb_secret_invented_and_never_printed";
    let old = "eyJhbGciOiJIUzI1NiJ9.eyJyb2xlIjoic2VydmljZV9yb2xlIn0.c2ln";
    for key in [
        secret,
        old,
        "",
        "sb_publishable_",
        "sb_publishable_a\r\nb: c",
    ] {
        s.more = words(&project.origin, key, &project);
        let why = s.refused_start();
        assert!(why.contains("must be its public one"), "{why}");
        assert!(key.is_empty() || key.starts_with("sb_pub") || !why.contains(key));
    }
    let all = words(&project.origin, KEY, &project);
    for (some, why) in [
        (all[..2].to_vec(), "--project-key"),
        (all[2..4].to_vec(), "--project"),
        (words(ISSUER, KEY, &project), "address of its own"),
        (words(PAGE, KEY, &project), "address of its own"),
        (words("http://localhost", KEY, &project), "https://"),
    ] {
        s.more = some;
        let told = s.refused_start();
        assert!(told.contains(why), "{told}");
    }
    s.more = all;
    s.more[5] = project.home.path().join("rules").to_str().unwrap().into();
    assert!(s.refused_start().contains("holds no certificate"));
    // A project with a certificate that nobody vouches for is away.
    s.more = words(&project.origin, KEY, &project)[..4].to_vec();
    s.start();
    s.joins(&project, ANN, "number-of-ann");
    let page = s.mails(ANN, &s.says_yes(ANN, &s.started()), &mail(ANN));
    assert_eq!(page.status, 503);
    assert!(project.state().calls.is_empty());
}
