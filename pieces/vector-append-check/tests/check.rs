use serde_json::json;
use vector_append_check::{check, Change::*, Row, Status, Verdict::*};

#[test]
fn append_and_object_member_order() {
    let old = r#"{"a":[{"x":1,"y":2}],"about":{"x":1,"y":2}}"#;
    let new = r#"{"about":{"y":2,"x":1},"a":[{"y":2,"x":1},false,null]}"#;
    let report = check(old, new).unwrap();
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({
            "verdict":"only-adds", "plain_changes":[],
            "sections":{"a":{"status":"present","before":1,"after":3,"added":2,"differences":[]}}
        })
    );
    assert_eq!(report.to_string(), "Only additions to vector sections.\nSection \"a\" is present. Rows before 1, after 3, added 2.\n");
}

#[test]
fn insertions_list_every_displaced_row() {
    for (new, start) in [(r#"{"a":[0,1,2,3]}"#, 0), (r#"{"a":[1,0,2,3]}"#, 1)] {
        let report = check(r#"{"a":[1,2,3]}"#, new).unwrap();
        assert_eq!(report.verdict, NotOnlyAdds);
        assert_eq!(report.sections["a"].added, 1);
        assert_eq!(
            report.sections["a"].differences,
            (start..3)
                .map(|index| Row {
                    index,
                    change: Moved
                })
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn changes_removals_and_duplicates() {
    for (old, new, expected) in [
        ("[1,2]", "[3,2]", vec![(0, Changed)]),
        ("[1,2]", "[2]", vec![(0, Removed), (1, Moved)]),
        ("[2,2]", "[2]", vec![(1, Removed)]),
        ("[1,2,2]", "[2,2]", vec![(0, Removed), (2, Moved)]),
        ("[1,2,3]", "[3,2,1]", vec![(0, Moved), (2, Moved)]),
    ] {
        let report = check(&format!(r#"{{"a":{old}}}"#), &format!(r#"{{"a":{new}}}"#)).unwrap();
        assert_eq!(report.verdict, NotOnlyAdds);
        assert_eq!(report.sections["a"].added, 0);
        assert_eq!(
            report.sections["a"].differences,
            expected
                .into_iter()
                .map(|(index, change)| Row { index, change })
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn section_transitions_and_metadata() {
    let report = check(
        r#"{"about":"old","form":true}"#,
        r#"{"about":"new","rows":[1,2],"profile":null}"#,
    )
    .unwrap();
    assert_eq!(report.verdict, OnlyAdds);
    assert_eq!(report.plain_changes, ["about", "form", "profile"]);
    assert_eq!(report.sections["rows"].status, Status::New);
    assert_eq!(report.sections["rows"].added, 2);
    for (new, status) in [("{}", Status::Gone), (r#"{"a":{}}"#, Status::NoLongerArray)] {
        for old in [r#"{"a":[]}"#, r#"{"a":[1]}"#] {
            let report = check(old, new).unwrap();
            assert_eq!(report.verdict, NotOnlyAdds);
            let section = &report.sections["a"];
            assert_eq!(section.status, status);
            assert_eq!(section.after, 0);
            assert_eq!(section.differences.len(), section.before);
            assert!(section.differences.iter().all(|row| row.change == Removed));
        }
    }
}

#[test]
fn text_is_linear_and_escapes_untrusted_names() {
    let report = check(
        r#"{"a\u001b[31m\n":[1,2,3,4],"about\u009b":0}"#,
        r#"{"a\u001b[31m\n":[2,1,0]}"#,
    )
    .unwrap();
    assert_eq!(
        report.to_string(),
        concat!(
            "Vector sections contain changes beyond additions.\n",
            "Section \"a\\u{1b}[31m\\n\" is present. Rows before 4, after 3, added 0.\n",
            "The row at index 0 moved.\n",
            "The row at index 1 moved.\n",
            "The row at index 2 changed.\n",
            "The row at index 3 was removed.\n",
            "Plain member \"about\\u{9b}\" changed.\n"
        )
    );
    assert_eq!(
        serde_json::to_value(report).unwrap()["verdict"],
        "not-only-adds"
    );
}

#[test]
fn refusals_locate_the_file_and_the_problem() {
    assert_eq!(
        check("{\n!}", "{}").unwrap_err(),
        "Fix the invalid JSON in the before file at line 2, column 1."
    );
    assert_eq!(
        check("{}", "").unwrap_err(),
        "Fix the invalid JSON in the after file at line 1, column 1."
    );
    assert_eq!(
        check("{}", " \n[]").unwrap_err(),
        "Use a JSON object at the top of the after file at byte 3."
    );
    let mut large = format!("{{}}{}", " ".repeat(8 * 1024 * 1024 - 2));
    check(&large, &large).unwrap();
    large.push(' ');
    assert_eq!(
        check(&large, "{}").unwrap_err(),
        "Reduce the before file to 8 MiB or less because it exceeds the limit at byte 8388609."
    );
}

#[test]
fn whole_numbers_beyond_64_bits_are_refused() {
    // Both round to the same double, so a changed row would look equal.
    let old = r#"{"a":[18446744073709551616]}"#;
    let new = r#"{"a":[18446744073709551617]}"#;
    assert_eq!(
        check(old, new).unwrap_err(),
        "Use a whole number that fits in 64 bits in the before file at byte 7, because a larger one cannot be compared exactly."
    );
    assert_eq!(
        check("{}", r#"{"a":[1,-9223372036854775809]}"#).unwrap_err(),
        "Use a whole number that fits in 64 bits in the after file at byte 9, because a larger one cannot be compared exactly."
    );
    // The largest and smallest that fit, a decimal, an exponent, and digits in a string.
    let fits = r#"{"a":[18446744073709551615,-9223372036854775808,1.00000000000000000000001,1e300,"99999999999999999999"]}"#;
    assert_eq!(check(fits, fits).unwrap().verdict, OnlyAdds);
    let other = fits.replace("18446744073709551615", "18446744073709551614");
    assert_eq!(check(fits, &other).unwrap().verdict, NotOnlyAdds);
    // A number that is not JSON keeps serde's refusal.
    for bad in ["01", "-", "1-2"] {
        assert!(check(&format!(r#"{{"a":[{bad}]}}"#), "{}")
            .unwrap_err()
            .starts_with("Fix the invalid JSON in the before file"));
    }
}

fn nested(levels: usize) -> String {
    format!(
        r#"{{"a":{}0{}}}"#,
        "[".repeat(levels - 1),
        "]".repeat(levels - 1)
    )
}

#[test]
fn nesting_counts_containers_outside_strings() {
    let text = json!({"a": format!("\\\"{}\\", "[{".repeat(65))}).to_string();
    check(&text, &nested(64)).unwrap();
}

#[test]
fn depth_65_in_child_on_two_mib_stack() {
    const CHILD: &str = "VECTOR_DEPTH_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "depth_65_in_child_on_two_mib_stack"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        return;
    }
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            assert_eq!(
                check("{}", &nested(65)).unwrap_err(),
                "Reduce nesting in the after file at byte 69 to at most 64 levels."
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
