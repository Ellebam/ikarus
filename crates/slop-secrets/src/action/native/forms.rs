//! What a write tool says about itself, in its description and in the help of its command.

const JIRA: &str = "\
--create PROJECT --fields JSON_OBJECT_OR_ARRAY_OF_1_TO_3
--update KEYS --fields JSON_OBJECT --if-updated UPDATED,...
--comment KEYS --body TEXT --if-updated UPDATED,...
--transition KEYS --to TRANSITION_OR_STATUS_NAME --if-updated UPDATED,...
--link KEY --type LINK_TYPE --to-issue KEY --if-updated UPDATED,UPDATED
KEYS are one to three tickets with commas between them. UPDATED is the field `updated` of each ticket, as `ikarus action jira-read --issue KEY` shows it. `ikarus action jira-read --transitions KEY` lists the names for --to. Not possible here are a move that requires a field without a default, files and deleting.";
const CONFLUENCE: &str = "\
--create-page PARENT_ID --pages '[{\"title\": T, \"body\": STORAGE}, ...]'
--update-page PAGE_IDS --body STORAGE --if-version N,...
--comment-page PAGE_IDS --body STORAGE --if-version N,...
PAGE_IDS are one to three pages with commas between them. N is the version number of each page, as `ikarus action confluence-read --page ID` shows it. Not possible here are inline comments, files and deleting.";
const WAIT: &str = "A write waits up to 30 minutes for one tap of the operator. When a notice says that the call was moved to the background, it is not finished and it has not failed. Its result comes by itself as the result of the same call, and until then you find it under the task number in that notice. Never send the write a second time meanwhile, a second request is refused.";

/// The forms of a write action, what it cannot do and how it waits.
pub fn forms(action: &str) -> Option<String> {
    let list = match action {
        "jira-write" => JIRA,
        "confluence-write" => CONFLUENCE,
        _ => return None,
    };
    Some(format!("{list}\n{WAIT}"))
}

/// Each form in the text is one that the writer accepts.
#[test]
fn every_listed_form_is_accepted() {
    let fill = |word: &str| match word {
        "PROJECT" => "DEMO".into(),
        "KEYS" => "DEMO-1,DEMO-2".into(),
        "KEY" => "DEMO-1".into(),
        "PARENT_ID" => "1".into(),
        "PAGE_IDS" => "1,2".into(),
        "N,..." => "3,4".into(),
        "UPDATED,..." | "UPDATED,UPDATED" => ["2026-01-01T00:00:00.000+0000"; 2].join(","),
        "JSON_OBJECT" | "JSON_OBJECT_OR_ARRAY_OF_1_TO_3" => r#"{"summary":"T"}"#.into(),
        other => other.to_owned(),
    };
    for (action, count) in [("jira-write", 5), ("confluence-write", 3)] {
        let text = forms(action).unwrap();
        let lines = text.lines().filter(|l| l.starts_with("--"));
        assert_eq!(lines.clone().count(), count);
        for line in lines {
            let (line, pages) = line.split_once(" '").unwrap_or((line, ""));
            let mut args = line.split(' ').map(fill).collect::<Vec<_>>();
            if !pages.is_empty() {
                args.push(r#"[{"title":"T","body":"<p>B</p>"}]"#.into());
            }
            if args[0] == "--link" {
                args[5] = "DEMO-2".into();
            }
            assert_eq!(
                crate::action::write::validate(action, &args),
                Ok(()),
                "{line}"
            );
        }
    }
    assert_eq!(forms("jira-read"), None);
}
