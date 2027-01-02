use super::*;

#[test]
fn january_second_and_a_lost_event() {
    let now = 1798891200;
    let mut group = Group::default();
    let mut rows = vec![];
    for task in ["one", "two", "three"] {
        rows.push(
            json!({"task":task,"kind":"review","mode":"diff","verdict":"passed","end":now-9000}),
        );
        group.observe(
            task,
            "Waiting on: Mac full test place, look again 12:30 UTC",
            "demo/own",
            &rows,
            &[],
        );
    }
    for (task, name) in [
        ("one", "io::once"),
        ("one", "io::once"),
        ("two", "io::once"),
        ("three", "io::other"),
    ] {
        rows.push(
            json!({"task":task,"kind":"gate","exit_code":1,"failed_tests":[name],"end":now-10000}),
        );
    }
    group.plan = vec![1, 2, 3];
    let pulls = [json!({"state":"MERGED","mergedAt":"2027-01-02T10:45:00Z"})];
    let results = group.findings(&rows, &pulls, now, true, true);
    assert_eq!(
        results
            .iter()
            .map(|f| (f["kind"].as_str().unwrap(), f["count"].as_u64().unwrap()))
            .collect::<Vec<_>>(),
        [("gate", 3), ("unclaimed", 3), ("flake", 2)]
    );
    assert!(results.iter().all(|f| f["next"].is_string()));
    assert_eq!(results[1]["work"], "#1, #2, #3");
    assert_eq!(group.findings(&rows, &pulls, now, false, false).len(), 1);
    assert!(!due(now + 3599, now));
    assert!(due(now + 3600, now));
}

#[test]
fn missing_room_and_valid_waits_are_quiet() {
    assert!(!room::enough(8., 8, 4 << 30, 30 << 30));
    assert!(!room::enough(1., 8, 1 << 30, 30 << 30));
    assert!(!room::enough(1., 8, 4 << 30, 9 << 30));
    assert!(room::enough(1., 8, 4 << 30, 30 << 30));
    let mut g = Group::default();
    for wait in [
        "an answer before the full test",
        "a date",
        "5 January",
        "the person",
    ] {
        g.observe("one", wait, "demo/own", &[], &[]);
    }
    assert!(g.findings(&[], &[], 0, true, true).is_empty());
}

#[test]
fn only_selected_unclaimed_tasks_with_done_blockers_are_ready() {
    let open = |n, wait| json!({"number":n,"state":"open","assignees":[],"labels":[],"body":wait});
    let mut tasks = vec![
        open(2, "Waits for #1"),
        open(3, "Waits for #2"),
        open(4, "Waits for #999"),
        open(5, ""),
        open(6, ""),
    ];
    tasks.push(json!({"number":1,"state":"closed"}));
    tasks[3]["labels"] = json!([{"name":"agent:claimed"}]);
    tasks[4]["assignees"] = json!([{}]);
    assert!(startable(&tasks[0], &tasks));
    assert!(tasks[1..].iter().all(|v| !startable(v, &tasks)));
}

#[test]
fn paired_room_reply_contains_no_work_details() {
    let v = super::super::status::remote(&json!({"host":"local","room":true})).unwrap();
    assert_eq!(v.as_object().unwrap().len(), 3);
    assert!(v["at"].is_u64() && v["place"].is_boolean() && v["room"].is_boolean());
    assert!(v["room"] == true || v["place"] == false);
}

#[test]
fn an_answer_or_date_cannot_be_satisfied_by_a_merge() {
    let mut group = Group::default();
    let pulls = [json!({"state":"MERGED","number":123})];
    let history = [json!({"kind":"review","task":"one","mode":"diff","verdict":"passed"})];
    for line in [
        "an answer about merge of https://github.com/demo/own/pull/123",
        "a place for a meeting",
        "5 January after merge of https://github.com/demo/own/pull/123",
    ] {
        group.observe("one", line, "demo/own", &history, &pulls);
    }
    assert!(group.findings(&history, &pulls, 0, true, true).is_empty());
}

#[test]
fn one_issue_number_is_looked_up_only_once() {
    let c: Config = serde_json::from_value(json!({"plans":{"demo/own":[1,1,1,5]}})).unwrap();
    let numbers: Vec<_> = c.plans["demo/own"].iter().map(|n| n.get()).collect();
    assert_eq!(numbers, [1, 5]);
}

#[test]
fn only_a_report_started_after_the_event_covers_it() {
    assert!(!covered(100, 99, 110));
    assert!(!covered(100, 100, 110));
    assert!(covered(100, 101, 110));
    assert!(!covered(100, 120, 110));
}

#[test]
fn resuming_one_wait_does_not_change_the_other_notice() {
    let pulls = [json!({"state":"MERGED","number":7})];
    let mut group = Group::default();
    let mut previous = Value::Null;
    for task in ["one", "two"] {
        group.observe(
            task,
            "merge of https://github.com/demo/own/pull/7",
            "demo/own",
            &[],
            &pulls,
        );
        let notices = group.findings(&[], &pulls, 0, false, false);
        if task == "one" {
            previous = notices[0].clone();
        } else {
            assert!(notices.contains(&previous));
            assert_eq!(notices.len(), 2);
        }
    }
}

#[test]
fn markdown_blockers_still_have_to_close() {
    for text in ["- Waits for #2", "**Waits for** #2", "* _Waits for_ #2"] {
        let issue = json!({"state":"open","assignees":[],"labels":[],"body":text});
        assert!(
            !startable(&issue, &[json!({"number":2,"state":"open"})]),
            "{text}"
        );
        assert!(
            startable(&issue, &[json!({"number":2,"state":"closed"})]),
            "{text}"
        );
    }
}
