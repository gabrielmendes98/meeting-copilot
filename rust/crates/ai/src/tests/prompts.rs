//! The prompt constants are verbatim copies of `src/agent.ts` and `src/main.ts`.

use crate::prompts::*;

fn electron_source(file: &str) -> Option<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src").join(file);
    std::fs::read_to_string(path).ok()
}

/// The text of a template literal `const NAME = `...`;` (these contain only `\n` escapes).
fn template_literal(source: &str, name: &str) -> String {
    let marker = format!("const {name} = `");
    let start = source.find(&marker).unwrap_or_else(|| panic!("{name} not found")) + marker.len();
    let end = start + source[start..].find("`;").expect("closing backtick");
    source[start..end].replace("\r\n", "\n").replace("\\n", "\n")
}

#[test]
fn template_prompts_match_agent_ts() {
    let Some(source) = electron_source("agent.ts") else {
        eprintln!("src/agent.ts not present; skipping the verbatim check");
        return;
    };
    assert_eq!(CONTEXT_RULES, template_literal(&source, "CONTEXT_RULES"));
    assert_eq!(CODING_RESPONSE_RULES, template_literal(&source, "CODING_RESPONSE_RULES"));
    assert_eq!(SCREENSHOT_PROMPT, template_literal(&source, "SCREENSHOT_PROMPT"));
    assert_eq!(FULL_SCREENSHOT_PROMPT, template_literal(&source, "FULL_SCREENSHOT_PROMPT"));
    for literal in [ASK_PROMPT, INTERVIEW_PROMPT, ARCHIVE_PROMPT, SMART_PROMPT, NO_QUESTION_PROMPT, NOTES_PROMPT, COMBINE_NOTES_PROMPT] {
        assert!(source.contains(&format!("\"{literal}\"")), "{literal} not in agent.ts");
    }
    assert!(source.contains(
        "`\\nWrite the response in ${outputLanguage()} unless the user explicitly asks for a different language.`"
    ));
    assert_eq!(
        response_language("English"),
        "\nWrite the response in English unless the user explicitly asks for a different language."
    );
}

#[test]
fn improve_solution_question_matches_main_ts() {
    let Some(source) = electron_source("main.ts") else {
        return;
    };
    assert!(source.contains(&format!("runChat(\"{IMPROVE_SOLUTION_QUESTION}\", false, true)")));
}
