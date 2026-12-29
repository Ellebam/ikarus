use super::*;
use serde_json::{Value, json};

fn page(text: &str, changes: Value) -> Result<String> {
    build(&Format::Storage, text, &parse(&changes.to_string())?)
}
fn ticket(text: &str, changes: Value) -> Result<String> {
    build(&Format::Wiki, text, &parse(&changes.to_string())?)
}

const PAGE: &str = concat!(
    r#"<h1>Notes</h1><h2>Rollout</h2><p>We start on Monday, see <a href="https://demo.invalid/a?x=1&amp;y=2">the list</a>. "#,
    r#"<ac:inline-comment-marker ac:ref="0a1b">Ask the team</ac:inline-comment-marker> first&nbsp;&ndash; always.</p>"#,
    r#"<ul><li>open</li><li>Backup<ul><li>open</li></ul></li></ul>"#,
    r#"<h3>Servers</h3><table><tbody><tr><th>Name</th><th>State</th></tr><tr><td>one</td><td>open</td></tr>"#,
    r#"<tr><td>two</td><td>open</td></tr></tbody></table><h2>Old</h2><p>We start on Monday, see nothing.</p>"#,
    r#"<ac:structured-macro ac:name="code"><ac:plain-text-body><![CDATA[if a < b && c]]></ac:plain-text-body></ac:structured-macro>"#,
);

/// Each case names the only bytes that differ afterwards.
#[test]
fn one_form_changes_every_layout_and_leaves_the_rest() {
    for (changes, old, new) in [
        // A paragraph around a link and a comment mark, in several places at once.
        (
            json!([{"in":["Rollout"],"old":"on Monday, see","new":"on Tuesday, see"},
                {"in":["Rollout"],"old":" first&nbsp;","new":" twice&nbsp;"}]),
            &[
                ("on Monday, see <a", "on Tuesday, see <a"),
                (" first&", " twice&"),
            ][..],
            "",
        ),
        // The words of a link and of a comment mark.
        (
            json!({"old":"the list","new":"our list"}),
            &[("the list", "our list")],
            "",
        ),
        (
            json!({"old":"Ask the team","new":"Ask us"}),
            &[("Ask the team", "Ask us")],
            "",
        ),
        // A heading, a list line, a table cell, code.
        (
            json!({"old":"<h2>Old</h2>","new":"<h2>Past</h2>"}),
            &[("<h2>Old", "<h2>Past")],
            "",
        ),
        (
            json!({"in":["<li>Backup"],"old":"open","new":"done"}),
            &[("Backup<ul><li>open", "Backup<ul><li>done")],
            "",
        ),
        (
            json!({"in":["<td>two</td>"],"old":"open","new":"done"}),
            &[("two</td><td>open", "two</td><td>done")],
            "",
        ),
        (
            json!({"old":"a < b","new":"a << b"}),
            &[("a < b", "a << b")],
            "",
        ),
        // Insert and remove a row, remove a link as a whole.
        (
            json!({"in":["<td>one</td>"],"after":"<td>open</td></tr>","old":"","new":"<tr><td>new</td><td>open</td></tr>"}),
            &[(
                "<tr><td>two",
                "<tr><td>new</td><td>open</td></tr><tr><td>two",
            )],
            "",
        ),
        (
            json!({"old":"<tr><td>two</td><td>open</td></tr>","new":""}),
            &[("<tr><td>two</td><td>open</td></tr>", "")],
            "",
        ),
        (
            json!({"old":"see <a href=\"https://demo.invalid/a?x=1&amp;y=2\">the list</a>","new":"see below"}),
            &[(
                "see <a href=\"https://demo.invalid/a?x=1&amp;y=2\">the list</a>",
                "see below",
            )],
            "",
        ),
        // A part of a section below a smaller heading, found step by step.
        (
            json!({"in":["<h2>Rollout</h2>","Servers","one"],"old":"open","new":"done"}),
            &[("one</td><td>open", "one</td><td>done")],
            "",
        ),
    ] {
        assert!(new.is_empty());
        let changes = if changes.is_array() {
            changes
        } else {
            json!([changes])
        };
        let wanted = old.iter().fold(PAGE.to_owned(), |text, (a, b)| {
            assert_eq!(text.matches(a).count(), 1, "{a}");
            text.replace(a, b)
        });
        assert_eq!(page(PAGE, changes.clone()), Ok(wanted), "{changes}");
    }
}

#[test]
fn an_unclear_place_stops() {
    for (change, reason) in [
        (json!({"old":"on Friday","new":"x"}), NOT_THERE),
        (json!({"old":"We start on Monday","new":"x"}), TWICE),
        (
            json!({"in":["<h2>Old</h2>"],"old":"Ask the team","new":"x"}),
            NOT_THERE,
        ),
        (json!({"in":["Gone"],"old":"open","new":"x"}), NO_CONTEXT),
        (json!({"in":["open"],"old":"open","new":"x"}), TWICE),
        (
            json!({"in":["Ask the team"],"old":"first","new":"x"}),
            NO_AREA,
        ),
        // The section of a heading ends at the next heading of its size.
        (
            json!({"in":["<h2>Rollout</h2>"],"old":"nothing","new":"x"}),
            NOT_THERE,
        ),
    ] {
        assert_eq!(page(PAGE, json!([change.clone()])), Err(reason), "{change}");
    }
    // Two places that overlap count as two.
    assert_eq!(
        page("<p>aaa</p>", json!([{"old":"aa","new":"b"}])),
        Err(TWICE)
    );
    let next = json!([{"old":"Ask ","new":"x"},{"old":"the team","new":"y"}]);
    assert_eq!(page(PAGE, next), Ok(PAGE.replace("Ask the team", "xy")));
    for changes in [
        json!([{"old":"Ask the","new":"x"},{"old":"the team","new":"y"}]),
        json!([{"after":"Ask ","old":"","new":"x"},{"after":"Ask ","old":"","new":"y"}]),
    ] {
        assert_eq!(page(PAGE, changes), Err(OVERLAP));
    }
}

#[test]
fn a_change_never_cuts_through_markup() {
    for (old, new) in [
        // Into a link, out of a comment mark, into an address, an attribute and an entity.
        (
            "see <a href=\"https://demo.invalid/a?x=1&amp;y=2\">the",
            "see the",
        ),
        ("team</ac:inline-comment-marker> first", "team first"),
        ("demo.invalid", "other.invalid"),
        ("0a1b", "0a1c"),
        ("nbsp", "ensp"),
        ("first&nb", "first"),
        // Half a list, a cell without its row, a row without its cells.
        ("Backup<ul>", "Backup"),
        ("<td>two</td>", ""),
        ("<td>two</td>", "two"),
        ("<tr><td>two</td><td>open</td></tr>", "<p>two</p>"),
        ("<li>open</li><li>Backup", "<li>Backup"),
        ("<td>two</td>", "<li>two</li>"),
        // Out of a code block.
        ("a < b", "a]]><b>c</b><![CDATA["),
        ("two", "two</td></tr><tr><td>three</td><td>x"),
    ] {
        let result = page(PAGE, json!([{"old":old,"new":new}]));
        assert!(
            matches!(result, Err(CUTS | WIDTH | NEW_BROKEN)),
            "{old} -> {new}: {result:?}"
        );
    }
    for new in [
        "<b>x",
        "x</p><p>y",
        "a & b",
        "<!-- x",
        "a < b",
        "<br>",
        "x]]>",
        "<!-- a--b -->",
        "<!-- a --->",
        "<a href=\"?a=1&b=2\">x</a>",
    ] {
        let result = page(PAGE, json!([{"old":"Ask the team","new":new}]));
        assert_eq!(result, Err(NEW_BROKEN), "{new}");
    }
    // Two changes cannot hide the text between them either.
    let hide =
        json!([{"old":"Ask the","new":"<!--"},{"after":"Ask the team","old":"","new":"-->"}]);
    assert_eq!(page(PAGE, hide), Err(NEW_BROKEN));
    assert_eq!(
        page("<p>a<b>c</p>", json!([{"old":"a","new":"x"}])),
        Err(UNREADABLE)
    );
}

#[test]
fn a_page_that_is_already_odd_can_still_change() {
    let odd = "<table><tbody><td>a</td><tr><td>ä</td><tr><td>c</td></tr></tr></tbody></table>";
    let change = |old: &str, new: &str| page(odd, json!([{"old":old,"new":new}]));
    assert_eq!(change("ä", "ö"), Ok(odd.replace('ä', "ö")));
    assert_eq!(change("ä", "<li>ö</li>"), Err(CUTS));
}

#[test]
fn a_context_stays_in_its_own_part() {
    let change = |text: &str, context: &[&str]| {
        page(text, json!([{"in":context,"old":"t.","new":"T"}])).map(|new| new.find('T'))
    };
    // Two sections in one list line, and a text that stands in no part of its section.
    let line = "<ul><li><h2>A</h2><p>x</p><p>t.</p><h2>B</h2><p>t.</p></li></ul><p>t.</p>";
    assert_eq!(change(line, &["<h2>A</h2>"]), Ok(line.find("t.")));
    assert_eq!(
        change(line, &["<h2>B</h2>"]),
        Ok(line.rfind("</li>").map(|i| i - 6))
    );
    assert_eq!(change(line, &["<h2>A</h2>", "x"]), Err(NO_AREA));
    // A heading in a cell does not end the section around the table.
    let cell = "<h2>A</h2><table><tbody><tr><td><h2>B</h2></td></tr></tbody></table><p>t.</p>";
    assert_eq!(change(cell, &["<h2>A</h2>"]), Ok(cell.find("t.")));
    assert_eq!(change(cell, &["<h2>B</h2>"]), Err(NOT_THERE));
    // The inner list line counts, not the one around it.
    let nested = "<ul><li>t. and a long text<ul><li>b t.</li></ul></li></ul>";
    assert_eq!(change(nested, &["b"]), Ok(nested.rfind("t.")));
}

#[test]
fn comments_and_code_are_followed_to_their_end() {
    let text = "<!-- a < b --><p>x [1] y</p><!----><p>z</p><ac:b><![CDATA[a]] > c]]></ac:b>";
    let change = |after: &str, old: &str, new: &str| {
        page(text, json!([{"after":after,"old":old,"new":new}]))
    };
    for (after, old, new) in [
        ("--><p>", "x [1] y", "n"),
        ("<!---->", "<p>z</p>", "<p>n</p>"),
        ("b -->", "<p>x [1] y</p>", "<p>n</p>"),
        ("<![CDATA[", "a", "1 < 2 & 3"),
        ("> c", "", "<d>"),
    ] {
        let wanted = text.replacen(&format!("{after}{old}"), &format!("{after}{new}"), 1);
        assert_eq!(change(after, old, new), Ok(wanted), "{old}");
    }
    for (after, old, new) in [
        ("<!-- ", "a", "n"),
        ("b ", "--><p>x", "n"),
        ("", "CDATA[a", "n"),
        ("> c]", "", "n"),
    ] {
        assert_eq!(change(after, old, new), Err(CUTS), "{after}{old}");
    }
    for new in ["<b>n</b/>", "<b>n</b c=\"1\">", "<b>n</i>"] {
        assert_eq!(change("<p>", "z", new), Err(NEW_BROKEN), "{new}");
    }
}

#[test]
fn a_table_holds_only_its_own_parts() {
    let head = "<thead><tr><th>a</th></tr></thead>";
    let table = format!("<table>{head}<tbody><tr><td>b</td></tr></tbody></table>");
    let change = |changes| page(&table, changes).map(|_| ());
    for (between, result) in [
        ("\n  ", Ok(())),
        ("x", Err(CUTS)),
        ("&amp;", Err(CUTS)),
        ("<p>x</p>", Err(CUTS)),
    ] {
        let insert = json!([{"after":"<tbody>","old":"","new":between}]);
        assert_eq!(change(insert), result, "{between}");
    }
    // A cell cannot reach out of the head or out of a table without a body.
    let reach = json!([{"old":"<th>a</th>","new":"<th rowspan=\"2\">a</th>"}]);
    assert_eq!(change(reach), Err(CUTS));
    let bare = "<table><tr><td>a</td></tr></table>";
    let reach = json!([{"old":"<td>a</td>","new":"<td rowspan=\"2\">a</td>"}]);
    assert_eq!(page(bare, reach), Err(CUTS));
    // A new table does not have to look like the one before it.
    let wide = "<table><tbody><tr><td>1</td><td>2</td></tr></tbody></table>";
    assert_eq!(
        change(json!([{"after":"</table>","old":"","new":wide}])),
        Ok(())
    );
}

#[test]
fn table_rows_keep_their_width() {
    // The first row is short, and one cell reaches into the next row.
    let table = concat!(
        "<table><tbody><tr><td>title</td></tr>",
        "<tr><td rowspan=\"2\">a</td><td>b</td><td>c</td></tr><tr><td>d</td><td>e</td></tr>",
        "<tr><td colspan=\"2\">f</td><td>g</td></tr></tbody></table>",
    );
    let ok = |changes| page(table, changes).map(|_| ());
    let last = "<td>g</td></tr>";
    assert_eq!(ok(json!([{"old":"title","new":"head"}])), Ok(()));
    assert_eq!(
        ok(json!([{"old":"<tr><td>title</td></tr>","new":"<tr><td>x</td></tr>"}])),
        Ok(())
    );
    for (row, fits) in [
        ("<tr><td>1</td><td>2</td><td>3</td></tr>", Ok(())),
        ("<tr><td colspan=\"3\">1</td></tr>", Ok(())),
        ("<tr><td>1</td><td>2</td></tr>", Err(WIDTH)),
        (
            "<tr><td>1</td><td>2</td><td>3</td><td>4</td></tr>",
            Err(WIDTH),
        ),
        (
            "<tr><td rowspan=\"2\">1</td><td>2</td><td>3</td></tr>",
            Err(CUTS),
        ),
    ] {
        assert_eq!(
            ok(json!([{"after":last,"old":"","new":row}])),
            fits,
            "{row}"
        );
    }
    // A size that is no clear number is refused, however it is written.
    for size in [
        "colspan=\"0\"",
        "ROWSPAN='x'",
        "rowspan=\"0\"",
        "colspan=\"1001\"",
    ] {
        let row = format!("<tr><td {size}>1</td><td>2</td><td>3</td></tr>");
        assert_eq!(
            ok(json!([{"after":last,"old":"","new":row}])),
            Err(CUTS),
            "{size}"
        );
    }
    let wide = "<tr><td COLSPAN=\"5\">1</td><td>2</td><td>3</td></tr>";
    assert_eq!(ok(json!([{"after":last,"old":"","new":wide}])), Err(WIDTH));
    // The next row loses the cell that reaches into it.
    let first = "<tr><td rowspan=\"2\">a</td><td>b</td><td>c</td></tr>";
    assert_eq!(ok(json!([{"old":first,"new":""}])), Err(WIDTH));
    assert_eq!(
        ok(json!([{"old":"<tr><td>d</td><td>e</td></tr>","new":""}])),
        Err(WIDTH)
    );
    assert_eq!(
        ok(json!([{"old":"<td>c</td>","new":"<td>c</td><td>x</td>"}])),
        Err(WIDTH)
    );
    // Only the rows right next to a new one count, above or below.
    let row = |n: usize| format!("<tr>{}</tr>", "<td>n</td>".repeat(n));
    for (after, fitting) in [
        ("<tbody>", &[1][..]),
        ("title</td></tr>", &[1, 3]),
        (last, &[3]),
    ] {
        for n in 1..=4 {
            let fits = if fitting.contains(&n) {
                Ok(())
            } else {
                Err(WIDTH)
            };
            assert_eq!(
                ok(json!([{"after":after,"old":"","new":row(n)}])),
                fits,
                "{after} {n}"
            );
        }
    }
    // A replaced row counts for its own place alone.
    let title = "<tr><td>title</td></tr>";
    let end = "<tr><td colspan=\"2\">f</td><td>g</td></tr>";
    assert_eq!(
        ok(json!([{"old":title,"new":row(3)},{"old":end,"new":row(3)}])),
        Err(WIDTH)
    );
    assert_eq!(
        ok(json!([{"old":title,"new":row(1)},{"old":end,"new":row(3)}])),
        Ok(())
    );
    let only = format!("<table><tbody>{}</tbody></table>", row(2));
    assert_eq!(
        page(&only, json!([{"old":row(2),"new":row(3)}])),
        Err(WIDTH)
    );
    // A whole table can be replaced, also by one of another form.
    let small = "<table><tbody><tr><td>x</td></tr><tr><td>1</td><td>2</td></tr></tbody></table>";
    assert_eq!(
        page(table, json!([{"old":table,"new":small}])).as_deref(),
        Ok(small)
    );
}

const TICKET: &str = concat!(
    "h2. Plan\r\nWe start on Monday, see [the list|https://demo.invalid/a].\r\n\r\n",
    "* open\r\n* Backup \\[x\\]\r\n\r\n||Name||State||\r\n|one|open|\r\n|two|[open|https://demo.invalid]|\r\n",
    "{code:java}\r\n* open {x}\r\n{code}\r\nh2. Old\r\nWe start on Monday, {color:red}never{color}.",
);

#[test]
fn a_ticket_takes_the_same_form() {
    for (change, old, new) in [
        (
            json!({"in":["h2. Plan"],"old":"on Monday","new":"on Tuesday"}),
            "on Monday, see",
            "on Tuesday, see",
        ),
        (
            json!({"in":["one"],"old":"open","new":"done"}),
            "one|open",
            "one|done",
        ),
        (
            json!({"after":"|one|open|","old":"","new":"\r\n|new|open|"}),
            "|one|open|",
            "|one|open|\r\n|new|open|",
        ),
        (
            json!({"old":"* Backup \\[x\\]\r\n","new":""}),
            "* Backup \\[x\\]\r\n",
            "",
        ),
        (
            json!({"after":"* Backup \\[x\\]","old":"","new":"\r\n* new"}),
            "\\[x\\]",
            "\\[x\\]\r\n* new",
        ),
        (
            json!({"old":"open {x}","new":"done {y"}),
            "open {x}",
            "done {y",
        ),
        (json!({"old":"never","new":"soon"}), "never", "soon"),
    ] {
        assert_eq!(TICKET.matches(old).count(), 1, "{old}");
        let wanted = TICKET.replace(old, new);
        assert_eq!(
            ticket(TICKET, json!([change.clone()])),
            Ok(wanted),
            "{change}"
        );
    }
    for (old, new, reason) in [
        ("on Monday", "x", TWICE),
        ("see [the", "see", CUTS),
        ("demo.invalid/a", "other.invalid", CUTS),
        ("{color:red}never", "never", CUTS),
        (" {x}\r\n{code}", "", CUTS),
        ("|one|open|", "|one|open|x|", WIDTH),
        ("one|", "one", WIDTH),
        ("never", "{color:red}x", NEW_BROKEN),
        ("open {x}", "{code}", CUTS),
        // The heading would become a part of the line above.
        ("list|https://demo.invalid/a].\r\n\r\n", "", CUTS),
        ("].\r\n\r\n", "].", CUTS),
        ("{code}\r\nh2. Old", "{code}h2. Old", NEW_BROKEN),
        // The rest of a line would stand in a line of its own.
        ("Backup", "Back\r\nup", CUTS),
        ("Backup", "Back\rup", CUTS),
        // Half a line break is a line break too.
        ("\nh2. Old\r\n", "* ", CUTS),
    ] {
        assert_eq!(
            ticket(TICKET, json!([{"old":old,"new":new}])),
            Err(reason),
            "{old} -> {new}"
        );
    }
}

#[test]
fn ticket_rows_and_fixed_width_text_have_clear_ends() {
    let text = "a {{b*c}} d\n\n  |one|two| \n|three|four\n|five|[x|https://demo.invalid]|\n";
    let change = |after: &str, old: &str, new: &str| {
        ticket(text, json!([{"after":after,"old":old,"new":new}]))
    };
    for (after, old, new) in [
        ("{{", "b", "|{1"),
        ("*", "c", "n"),
        ("", "{{b*c}}", "n"),
        ("|", "one", "n"),
        ("|", "two", "n"),
        ("|three|", "four", "n"),
        ("|", "five", "n"),
    ] {
        let wanted = text.replacen(&format!("{after}{old}"), &format!("{after}{new}"), 1);
        assert_eq!(change(after, old, new), Ok(wanted), "{old}");
    }
    for (after, old, new, reason) in [
        ("", "{b", "n", CUTS),
        ("c}", "} d", "n", CUTS),
        ("|two|", "", "n", CUTS),
        ("|", "four", "a|b", WIDTH),
        ("|three|", "four", "", WIDTH),
        ("|", "one", "a|b", WIDTH),
        ("|two| \n", "", "|1|\n", WIDTH),
        ("|two| \n", "", "|1|2|3|\n", WIDTH),
    ] {
        assert_eq!(
            change(after, old, new),
            Err(reason),
            "{after}{old} -> {new}"
        );
    }
    assert!(change("|two| \n", "", "|1|2|\n").is_ok());
}

#[test]
fn a_list_of_changes_is_closed() {
    for bad in [
        json!([]),
        json!({"old":"a","new":"b"}),
        json!([{"old":"a","new":"a"}]),
        json!([{"old":"","new":"b"}]),
        json!([{"old":"a"}]),
        json!([{"old":"a","new":"b","all":true}]),
        json!([{"in":[""],"old":"a","new":"b"}]),
        json!([{"old":"a","new":"b\u{1b}"}]),
        json!(vec![json!({"old":"a","new":"b"}); MAX_CHANGES + 1]),
    ] {
        assert!(parse(&bad.to_string()).is_err(), "{bad}");
    }
    let most = json!(vec![json!({"old":"a","new":"b"}); MAX_CHANGES]);
    assert!(parse(&most.to_string()).is_ok());
}

#[test]
fn a_ticket_change_takes_in_no_text_that_it_does_not_name() {
    let text = "h2. Plan\nHidden one.\n* item\nHidden two.\n|a|b\nHidden three.\n{info}Note this{info}\nuse {id} here";
    let change = |after: &str, old: &str, new: &str| {
        ticket(text, json!([{"after":after,"old":old,"new":new}])).map(|_| ())
    };
    for (after, old, new) in [
        // The next line would become a part of the heading, the list line or the row.
        ("Plan", "\n", " "),
        ("item", "\n", " "),
        ("|b", "\n", " "),
        // The rest of a line would become a heading, a list line or a row.
        ("", "Hidden one", "h1. Hidden"),
        ("Hidden one.\n", "", "* "),
        ("Hidden", " three", "\n|three"),
        // Half a macro, or a new one without its end.
        ("", "{info}Note", "Note"),
        ("", "Hidden two", "{html}Hidden"),
        ("Note ", "this", "{info}"),
    ] {
        assert_eq!(change(after, old, new), Err(CUTS), "{after}{old} -> {new}");
    }
    for (after, old, new) in [
        ("", "h2. Plan", "h3. Aim"),
        ("Plan", "", " and aim\n\n* new\n* list"),
        ("Hidden one.\n", "", "* new\n"),
        ("", "{info}Note this{info}", "{warning}This{warning}"),
        ("Note", " this", " {anchor:x}that"),
        ("use ", "{id}", "it"),
        ("", "here", "now"),
    ] {
        assert_eq!(change(after, old, new), Ok(()), "{after}{old} -> {new}");
    }
}

#[test]
fn an_old_fault_never_pays_for_a_new_one() {
    let text = "Uses {id} here.\nParagraph one.\nHidden end.\nbq. Quote\nHidden quote.";
    for changes in [
        json!([{"old":"{id}","new":"{html}"}]),
        json!([{"old":"{id}","new":"it"},{"old":"Paragraph","new":"{html}Paragraph"}]),
        // A quoted line is a line of its own too.
        json!([{"after":"Quote","old":"\n","new":" "}]),
        json!([{"old":"Paragraph","new":"bq. Paragraph"}]),
        json!([{"old":"Paragraph","new":"[{info}]"}]),
        json!([{"old":"Paragraph","new":"{{ {info} }}"}]),
        json!([{"old":"Hidden end","new":"Hidden\r\nbq. end"}]),
    ] {
        assert_eq!(ticket(text, changes.clone()), Err(CUTS), "{changes}");
    }
    let fine = json!([{"old":"{id}","new":"it"},{"old":"Quote","new":"Word"}]);
    assert!(ticket(text, fine).is_ok());
    assert!(ticket(text, json!([{"old":"Uses","new":"Takes"}])).is_ok());
    assert!(ticket(text, json!([{"old":"Uses","new":"\\ü \\😀"}])).is_ok());

    let text =
        "<p><td>x</td></p><table><tbody><tr><td>a</td><td>b</td><td>c</td></tr></tbody></table>";
    let row =
        |cells: &str| json!({"after":"<td>c</td></tr>","old":"","new":format!("<tr>{cells}</tr>")});
    let gone = json!({"old":"<td>x</td>","new":""});
    let good = row("<td>1</td><td>2</td><td>3</td>");
    assert!(page(text, json!([gone, good])).is_ok());
    assert!(page(text, json!([good])).is_ok());
    for cells in [
        "<td colspan=\"0\">1</td><td>2</td><td>3</td>",
        "<td rowspan=\"2\">1</td><td>2</td><td>3</td>",
    ] {
        assert_eq!(page(text, json!([gone, row(cells)])), Err(CUTS), "{cells}");
    }
    // Only a real attribute gives a cell its size.
    for (cells, reason) in [
        ("<td title=\"x colspan='3'\">1</td>", WIDTH),
        (
            "<td title=\"x colspan='1'\" colspan=\"9\">1</td><td>2</td><td>3</td>",
            WIDTH,
        ),
        (
            "<td title=\"x rowspan='1'\" rowspan=\"bad\">1</td><td>2</td><td>3</td>",
            CUTS,
        ),
        ("<td colspan=\"1'bad\">1</td><td>2</td><td>3</td>", CUTS),
        ("<td colspan=\"+3\">1</td>", CUTS),
        ("<td colspan=\"\">1</td><td>2</td><td>3</td>", CUTS),
        ("<td colspan=\"3\" COLSPAN=\"1\">1</td>", CUTS),
        ("<td colspan=\"1\" COLSPAN=\"3\">1</td>", CUTS),
        (
            "<td colspan=\"1\" colspan=\"9\">1</td><td>2</td><td>3</td>",
            NEW_BROKEN,
        ),
    ] {
        assert_eq!(page(text, json!([row(cells)])), Err(reason), "{cells}");
    }
}
