//! Language catalog and file-type detection.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    pub id: &'static str,
    pub name: &'static str,
    /// Token or name used to look up the syntect syntax definition.
    pub syntax: &'static str,
    pub extensions: &'static [&'static str],
    pub badge: &'static str,
}

/// Languages offered in the Language menu. The order is the order shown to users.
pub const LANGUAGES: &[Language] = &[
    Language { id: "plain", name: "纯文本", syntax: "Plain Text", extensions: &["txt", "text", "log"], badge: "TXT" },
    Language { id: "rust", name: "Rust", syntax: "Rust", extensions: &["rs"], badge: "RS" },
    Language { id: "python", name: "Python", syntax: "Python", extensions: &["py", "pyw", "pyi"], badge: "PY" },
    Language { id: "javascript", name: "JavaScript", syntax: "JavaScript", extensions: &["js", "mjs", "cjs", "jsx"], badge: "JS" },
    Language { id: "typescript", name: "TypeScript", syntax: "JavaScript", extensions: &["ts", "tsx"], badge: "TS" },
    Language { id: "json", name: "JSON", syntax: "JSON", extensions: &["json", "jsonc", "geojson"], badge: "{}" },
    Language { id: "toml", name: "TOML", syntax: "Java Properties", extensions: &["toml", "lock"], badge: "TM" },
    Language { id: "yaml", name: "YAML", syntax: "YAML", extensions: &["yaml", "yml"], badge: "YM" },
    Language { id: "markdown", name: "Markdown", syntax: "Markdown", extensions: &["md", "markdown", "mdx"], badge: "MD" },
    Language { id: "c", name: "C", syntax: "C", extensions: &["c", "h"], badge: "C" },
    Language { id: "cpp", name: "C++", syntax: "C++", extensions: &["cpp", "cc", "cxx", "hpp", "hh", "hxx"], badge: "C++" },
    Language { id: "csharp", name: "C#", syntax: "C#", extensions: &["cs"], badge: "C#" },
    Language { id: "go", name: "Go", syntax: "Go", extensions: &["go"], badge: "GO" },
    Language { id: "java", name: "Java", syntax: "Java", extensions: &["java"], badge: "JV" },
    Language { id: "kotlin", name: "Kotlin", syntax: "Java", extensions: &["kt", "kts"], badge: "KT" },
    Language { id: "swift", name: "Swift", syntax: "Java", extensions: &["swift"], badge: "SW" },
    Language { id: "html", name: "HTML", syntax: "HTML", extensions: &["html", "htm", "xhtml"], badge: "<>" },
    Language { id: "css", name: "CSS", syntax: "CSS", extensions: &["css", "scss", "sass", "less"], badge: "CSS" },
    Language { id: "xml", name: "XML", syntax: "XML", extensions: &["xml", "svg", "plist", "xaml"], badge: "XML" },
    Language { id: "shell", name: "Shell", syntax: "Bourne Again Shell (bash)", extensions: &["sh", "bash", "zsh", "fish"], badge: "SH" },
    Language { id: "sql", name: "SQL", syntax: "SQL", extensions: &["sql"], badge: "SQL" },
    Language { id: "lua", name: "Lua", syntax: "Lua", extensions: &["lua"], badge: "LUA" },
    Language { id: "ruby", name: "Ruby", syntax: "Ruby", extensions: &["rb", "erb", "gemspec"], badge: "RB" },
    Language { id: "php", name: "PHP", syntax: "PHP", extensions: &["php", "phtml"], badge: "PHP" },
    Language { id: "perl", name: "Perl", syntax: "Perl", extensions: &["pl", "pm"], badge: "PL" },
    Language { id: "r", name: "R", syntax: "R", extensions: &["r", "rmd"], badge: "R" },
    Language { id: "scala", name: "Scala", syntax: "Scala", extensions: &["scala", "sc"], badge: "SC" },
    Language { id: "haskell", name: "Haskell", syntax: "Haskell", extensions: &["hs", "lhs"], badge: "HS" },
    Language { id: "lisp", name: "Lisp", syntax: "Lisp", extensions: &["lisp", "lsp", "cl", "el"], badge: "λ" },
    Language { id: "batch", name: "Batch", syntax: "Batch File", extensions: &["bat", "cmd"], badge: "BAT" },
    Language { id: "makefile", name: "Makefile", syntax: "Makefile", extensions: &["mk", "make"], badge: "MK" },
    Language { id: "diff", name: "Diff", syntax: "Diff", extensions: &["diff", "patch"], badge: "±" },
    Language { id: "latex", name: "LaTeX", syntax: "LaTeX", extensions: &["tex", "sty", "cls"], badge: "TEX" },
    Language { id: "properties", name: "Properties / INI", syntax: "Java Properties", extensions: &["ini", "cfg", "conf", "properties", "env"], badge: "INI" },
    Language { id: "dockerfile", name: "Dockerfile", syntax: "Bourne Again Shell (bash)", extensions: &["dockerfile"], badge: "DK" },
];

pub fn find_by_id(id: &str) -> &'static Language {
    LANGUAGES.iter().find(|l| l.id == id).unwrap_or(&LANGUAGES[0])
}

pub fn plain() -> &'static Language {
    &LANGUAGES[0]
}

/// Detect a language from a path and (optionally) the first line of its content.
pub fn detect_language(path: Option<&Path>, text: &str) -> &'static Language {
    if let Some(path) = path {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        // Special file names without useful extensions.
        if name == "makefile" || name == "gnumakefile" || name == "bsdmakefile" {
            return find_by_id("makefile");
        }
        if name == "dockerfile" || name.starts_with("dockerfile.") {
            return find_by_id("dockerfile");
        }
        if name == "cargo.lock" {
            return find_by_id("toml");
        }
        if name == ".gitignore" || name == ".gitattributes" || name == ".editorconfig" {
            return find_by_id("properties");
        }
        if name == ".bashrc" || name == ".zshrc" || name == ".profile" || name == ".zprofile" {
            return find_by_id("shell");
        }
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let ext = ext.to_ascii_lowercase();
            if let Some(lang) = LANGUAGES.iter().find(|l| l.extensions.contains(&ext.as_str())) {
                return lang;
            }
        }
    }
    // Shebang / modeline detection for untitled or unknown files.
    let first_line = text.lines().next().unwrap_or("");
    if first_line.starts_with("#!") {
        let line = first_line.to_ascii_lowercase();
        if line.contains("python") {
            return find_by_id("python");
        }
        if line.contains("node") || line.contains("deno") || line.contains("bun") {
            return find_by_id("javascript");
        }
        if line.contains("ruby") {
            return find_by_id("ruby");
        }
        if line.contains("perl") {
            return find_by_id("perl");
        }
        if line.contains("bash") || line.contains("zsh") || line.contains("sh") {
            return find_by_id("shell");
        }
    }
    if first_line.starts_with("<?xml") {
        return find_by_id("xml");
    }
    if first_line.starts_with("<!DOCTYPE html") || first_line.starts_with("<html") {
        return find_by_id("html");
    }
    plain()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn detects_common_files() {
        assert_eq!(detect_language(Some(Path::new("src/main.rs")), "").id, "rust");
        assert_eq!(detect_language(Some(Path::new("Cargo.toml")), "").id, "toml");
        assert_eq!(detect_language(Some(Path::new("Makefile")), "").id, "makefile");
        assert_eq!(detect_language(Some(Path::new("Dockerfile")), "").id, "dockerfile");
        assert_eq!(detect_language(None, "#!/usr/bin/env python3\nprint(1)").id, "python");
        assert_eq!(detect_language(Some(Path::new("notes.unknownext")), "").id, "plain");
    }
}
