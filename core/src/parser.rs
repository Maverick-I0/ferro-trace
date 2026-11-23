use serde::{Deserialize, Serialize};
use thiserror::Error;
use tree_sitter::{Language, Node, Parser};

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("Unsupported language: {0}")]
    UnsupportedLanguage(String),

    #[error("Failed to configure Tree-sitter language grammar")]
    LanguageConfigError,

    #[error("Tree-sitter failed to produce a syntax tree")]
    TreeGenerationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SupportedLanguage {
    JavaScript,
    TypeScript,
    Python,
}

impl SupportedLanguage {
    pub fn from_str(lang: &str) -> Result<Self, ParseError> {
        match lang.trim().to_lowercase().as_str() {
            "js" | "javascript" | "jsx" => Ok(Self::JavaScript),
            "ts" | "typescript" | "tsx" => Ok(Self::TypeScript),
            "py" | "python" => Ok(Self::Python),
            other => Err(ParseError::UnsupportedLanguage(other.to_string())),
        }
    }

    fn tree_sitter_language(self) -> Language {
        match self {
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedFunction {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub start_line: usize,
    pub end_line: usize,
    pub start_col: usize,
    pub end_col: usize,
    pub code_excerpt: String,
}

/// Parses source code and returns extracted functions with bounded code excerpts.
pub fn extract_functions(
    source_code: &str,
    language_str: &str,
    file_path: &str,
    max_excerpt_lines: usize,
) -> Result<Vec<ExtractedFunction>, ParseError> {
    let lang = SupportedLanguage::from_str(language_str)?;
    let mut parser = Parser::new();

    parser
        .set_language(&lang.tree_sitter_language())
        .map_err(|_| ParseError::LanguageConfigError)?;

    let tree = parser
        .parse(source_code, None)
        .ok_or(ParseError::TreeGenerationFailed)?;

    let source_bytes = source_code.as_bytes();
    let lines: Vec<&str> = source_code.lines().collect();
    let mut functions = Vec::new();

    walk_ast(
        tree.root_node(),
        source_bytes,
        &lines,
        lang,
        file_path,
        max_excerpt_lines.max(1),
        &mut functions,
    );

    Ok(functions)
}

fn walk_ast(
    node: Node,
    source: &[u8],
    lines: &[&str],
    lang: SupportedLanguage,
    file_path: &str,
    max_excerpt_lines: usize,
    results: &mut Vec<ExtractedFunction>,
) {
    if let Some((name, kind)) = identify_function_node(node, source, lang) {
        let start = node.start_position();
        let end = node.end_position();
        let start_line = start.row + 1;
        let end_line = end.row + 1;

        let code_excerpt = build_code_excerpt(lines, start_line, end_line, max_excerpt_lines);
        let id = format!("{}::{}:{}", file_path, name, start_line);

        results.push(ExtractedFunction {
            id,
            name,
            kind,
            start_line,
            end_line,
            start_col: start.column + 1,
            end_col: end.column + 1,
            code_excerpt,
        });
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_ast(
            child,
            source,
            lines,
            lang,
            file_path,
            max_excerpt_lines,
            results,
        );
    }
}

/// Identifies function-like AST nodes and resolves their human-readable names.
fn identify_function_node(
    node: Node,
    source: &[u8],
    lang: SupportedLanguage,
) -> Option<(String, String)> {
    match lang {
        SupportedLanguage::JavaScript | SupportedLanguage::TypeScript => match node.kind() {
            "function_declaration" | "generator_function_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .and_then(|n| n.utf8_text(source).ok())
                    .unwrap_or("<anonymous>")
                    .to_string();
                Some((name, "function".to_string()))
            }
            "method_definition" => {
                let name = node
                    .child_by_field_name("name")
                    .and_then(|n| n.utf8_text(source).ok())
                    .unwrap_or("<anonymous_method>")
                    .to_string();
                Some((name, "method".to_string()))
            }
            "arrow_function" | "function_expression" => {
                let name = resolve_js_assigned_name(node, source)
                    .unwrap_or_else(|| "<anonymous_arrow>".to_string());
                Some((name, "arrow_function".to_string()))
            }
            _ => None,
        },
        SupportedLanguage::Python => match node.kind() {
            "function_definition" => {
                let name = node
                    .child_by_field_name("name")
                    .and_then(|n| n.utf8_text(source).ok())
                    .unwrap_or("<anonymous>")
                    .to_string();
                Some((name, "function".to_string()))
            }
            _ => None,
        },
    }
}

/// Looks upward for `const foo = () => {}` or `obj.foo = () => {}` bindings.
fn resolve_js_assigned_name(node: Node, source: &[u8]) -> Option<String> {
    let parent = node.parent()?;
    match parent.kind() {
        "variable_declarator" => parent
            .child_by_field_name("name")
            .and_then(|n| n.utf8_text(source).ok())
            .map(|s| s.to_string()),
        "assignment_expression" => parent
            .child_by_field_name("left")
            .and_then(|n| n.utf8_text(source).ok())
            .map(|s| s.to_string()),
        "pair" => parent
            .child_by_field_name("key")
            .and_then(|n| n.utf8_text(source).ok())
            .map(|s| s.to_string()),
        _ => None,
    }
}

/// Extracts a bounded, line-numbered snippet so the UI never needs to re-read disk files.
fn build_code_excerpt(
    lines: &[&str],
    start_line: usize,
    end_line: usize,
    max_lines: usize,
) -> String {
    if lines.is_empty() || start_line == 0 || start_line > lines.len() {
        return String::new();
    }

    let start_idx = start_line - 1;
    let clamped_end_idx = end_line.min(lines.len());
    let slice_end_idx = (start_idx + max_lines).min(clamped_end_idx);

    let mut excerpt_lines = Vec::with_capacity(slice_end_idx - start_idx + 1);
    for (offset, line) in lines[start_idx..slice_end_idx].iter().enumerate() {
        let current_line_num = start_line + offset;
        excerpt_lines.push(format!("{:>4} | {}", current_line_num, line));
    }

    if clamped_end_idx > slice_end_idx {
        excerpt_lines.push(format!(
            "     | ... ({} more lines)",
            clamped_end_idx - slice_end_idx
        ));
    }

    excerpt_lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typescript_functions_and_excerpts() {
        let sample_ts = r#"
export function fetchUserData(userId: string): Promise<User> {
    const endpoint = `/api/v1/users/${userId}`;
    return httpClient.get(endpoint);
}

const transformPayload = (raw: unknown) => {
    if (!raw) throw new Error("Empty payload");
    return JSON.stringify(raw);
};
"#;
        let funcs = extract_functions(sample_ts, "typescript", "src/userService.ts", 6)
            .expect("should parse valid TypeScript");

        assert_eq!(funcs.len(), 2);
        assert_eq!(funcs[0].name, "fetchUserData");
        assert_eq!(funcs[0].start_line, 2);
        assert_eq!(funcs[0].end_line, 5);
        assert!(funcs[0]
            .code_excerpt
            .contains("2 | export function fetchUserData"));

        assert_eq!(funcs[1].name, "transformPayload");
        assert_eq!(funcs[1].kind, "arrow_function");
        assert_eq!(funcs[1].start_line, 7);
    }
}
