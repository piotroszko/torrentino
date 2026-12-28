use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::comments;

const WARNING_LINE_LIMIT: usize = 350;
const ERROR_LINE_LIMIT: usize = 550;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViolationKind {
    Comment,
    LineCount,
}

const fn severity_for(kind: ViolationKind, line_count: usize) -> &'static str {
    match kind {
        ViolationKind::Comment => "error",
        ViolationKind::LineCount if line_count > ERROR_LINE_LIMIT => "error",
        ViolationKind::LineCount => "warning",
    }
}

pub fn check(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    collect_rust_files(root, &mut files)?;
    files.sort();

    let mut findings = Vec::new();
    for path in files {
        let source = fs::read_to_string(&path)?;
        let line_count = source.lines().count();
        let relative = path
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        for (line, kind, message) in source_violations(&source) {
            let severity = severity_for(kind, line_count);
            findings.push((relative.clone(), line, severity, message));
        }
    }

    for (path, line, severity, message) in &findings {
        if env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
            println!("::{severity} file={path},line={line}::{message}");
        } else {
            println!("{path}:{line}: {severity}: {message}");
        }
    }
    let errors = findings
        .iter()
        .filter(|finding| finding.2 == "error")
        .count();
    println!(
        "source policy: {} finding(s), {errors} error(s)",
        findings.len()
    );
    if errors > 0 {
        return Err(format!("source policy found {errors} error(s)").into());
    }
    Ok(())
}

fn source_violations(source: &str) -> Vec<(usize, ViolationKind, String)> {
    let lines: Vec<_> = source.lines().collect();
    if lines
        .first()
        .is_some_and(|first| first.trim_start().starts_with("// @generated"))
    {
        return Vec::new();
    }

    let mut findings = Vec::new();
    if let Some(message) = line_count_warning(lines.len()) {
        findings.push((1, ViolationKind::LineCount, message));
    }
    append_comment_findings(source, &lines, &mut findings);
    findings
}

fn line_count_warning(count: usize) -> Option<String> {
    if count > ERROR_LINE_LIMIT {
        Some(format!(
            "file has {count} lines (limit: {ERROR_LINE_LIMIT})"
        ))
    } else if count > WARNING_LINE_LIMIT {
        Some(format!(
            "file has {count} lines (guideline: {WARNING_LINE_LIMIT})"
        ))
    } else {
        None
    }
}

fn append_comment_findings(
    source: &str,
    lines: &[&str],
    findings: &mut Vec<(usize, ViolationKind, String)>,
) {
    let comments = comments::collect(source);
    let mut active_doc_section = false;
    let mut active_safety_comment = false;
    for (index, line) in lines.iter().enumerate() {
        let line_number = index + 1;
        let Some(comment) = comments.get(&line_number) else {
            active_doc_section = false;
            active_safety_comment = false;
            continue;
        };
        if let Some(reason) = comment_violation(
            line,
            comment,
            &mut active_doc_section,
            &mut active_safety_comment,
        ) {
            findings.push((line_number, ViolationKind::Comment, reason.to_owned()));
        }
    }
}

fn comment_violation(
    line: &str,
    comment: &comments::Comment,
    active_doc_section: &mut bool,
    active_safety_comment: &mut bool,
) -> Option<&'static str> {
    let standalone = line[..comment.column].trim().is_empty();
    let stripped = comment.text.trim_start();
    let is_doc = stripped.starts_with("///") && !stripped.starts_with("////");
    let is_line = stripped.starts_with("//") && !is_doc && !stripped.starts_with("//!");

    if !standalone {
        *active_doc_section = false;
        *active_safety_comment = false;
        return Some("inline comments are not allowed");
    }
    if stripped.starts_with("/*") {
        *active_doc_section = false;
        *active_safety_comment = false;
        return Some("block comments are not allowed");
    }
    if stripped.starts_with("// SAFETY:") {
        *active_doc_section = false;
        *active_safety_comment = true;
        return None;
    }
    if is_line && *active_safety_comment {
        *active_doc_section = false;
        return None;
    }
    doc_comment_violation(stripped, is_doc, active_doc_section, active_safety_comment)
}

fn doc_comment_violation(
    comment: &str,
    is_doc: bool,
    active_doc_section: &mut bool,
    active_safety_comment: &mut bool,
) -> Option<&'static str> {
    if !is_doc {
        *active_doc_section = false;
        *active_safety_comment = false;
        return Some("comment is not an allowed SAFETY comment or doc section");
    }
    let text = comment[3..].trim();
    if ["# Errors", "# Panics", "# Safety"].contains(&text) {
        *active_doc_section = true;
        *active_safety_comment = false;
        return None;
    }
    if text.starts_with("# ") {
        *active_doc_section = false;
        *active_safety_comment = false;
        return Some("only Errors, Panics, and Safety doc sections are allowed");
    }
    if *active_doc_section {
        *active_safety_comment = false;
        None
    } else {
        Some("doc comments are allowed only in Errors, Panics, and Safety sections")
    }
}

fn is_ignored_directory(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some(".git" | "target")
    )
}

fn collect_rust_files(path: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            if is_ignored_directory(&path) {
                continue;
            }
            collect_rust_files(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ViolationKind, is_ignored_directory, severity_for, source_violations};

    #[test]
    fn classifies_comments_and_line_limits_unconditionally() {
        assert_eq!(severity_for(ViolationKind::Comment, 1), "error");
        assert_eq!(severity_for(ViolationKind::LineCount, 350), "warning");
        assert_eq!(severity_for(ViolationKind::LineCount, 550), "warning");
        assert_eq!(severity_for(ViolationKind::LineCount, 551), "error");
    }

    #[test]
    fn applies_line_count_thresholds_and_generated_exemption() {
        assert_eq!(source_violations(&"fn main() {}\n".repeat(350)), Vec::new());
        assert_eq!(source_violations(&"fn main() {}\n".repeat(351)).len(), 1);
        assert_eq!(source_violations(&"fn main() {}\n".repeat(550)).len(), 1);
        assert_eq!(source_violations(&"fn main() {}\n".repeat(551)).len(), 1);
        let generated = format!("// @generated by a tool\n{}", "// ordinary\n".repeat(551));
        assert_eq!(source_violations(&generated), Vec::new());
        assert!(!is_ignored_directory(std::path::Path::new("ported")));
        assert!(!is_ignored_directory(std::path::Path::new("src/ported")));
        assert!(!is_ignored_directory(std::path::Path::new("src")));
    }

    #[test]
    fn accepts_only_safety_and_selected_doc_sections() {
        let source = "// SAFETY: invariant\n// continued rationale\n/// # Errors\n/// details\n/// # Panics\n/// details\n/// # Safety\n/// details\n";
        assert_eq!(source_violations(source), Vec::new());
    }

    #[test]
    fn rejects_other_comments_but_ignores_comment_text_in_strings() {
        let source = "let quote = b'\\\"'; let slash = '/'; let bytes = b\"// not a comment\"; let text = r#\"/* not a comment\"#;\n// ordinary comment\n";
        let violations = source_violations(source);
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].1, ViolationKind::Comment);
    }

    #[test]
    fn rejects_every_line_of_block_comments() {
        let violations = source_violations("/* block\n * continuation\n */\n");
        assert_eq!(violations.len(), 3);
        assert!(
            violations
                .iter()
                .all(|finding| finding.1 == ViolationKind::Comment)
        );
    }
}
