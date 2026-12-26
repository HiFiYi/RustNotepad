//! Integration-style tests that drive the real App state machine on a headless egui context.

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::app::{cursor_info, App, Cmd, Modal, StartupOptions, Workspace};
use crate::document::{byte_at_char, char_at_line_col, line_char_range, PendingSelection};
use crate::encoding::{Encoding, LineEnding};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustnotepad-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
}

fn app_with_files(tag: &str, files: &[(&str, &str)]) -> (App, egui::Context, PathBuf, Vec<PathBuf>) {
    let root = temp_dir(tag);
    let cfg = root.join("cfg");
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let mut paths = Vec::new();
    for (name, content) in files {
        let p = work.join(name);
        write(&p, content.as_bytes());
        paths.push(p);
    }
    let ctx = egui::Context::default();
    let app = App::new_with_ctx(
        &ctx,
        StartupOptions { paths: paths.clone(), config_dir: Some(cfg), no_restore: true, ..Default::default() },
    );
    (app, ctx, root, paths)
}

#[test]
fn open_edit_save_encodings_and_session_restore() {
    let (mut app, ctx, root, paths) = app_with_files("roundtrip", &[("a.txt", "one\ntwo\n"), ("b.txt", "beta")]);
    assert_eq!(app.docs.len(), 2);
    assert_eq!(app.active, Some(0));
    assert_eq!(app.docs[0].title, "a.txt");
    assert!(!app.docs[0].is_dirty());

    // Edit + save
    app.docs[0].text.push_str("three\n");
    app.docs[0].touch();
    assert!(app.docs[0].is_dirty());
    assert!(app.save_index(&ctx, 0, false));
    assert!(!app.docs[0].is_dirty());
    assert_eq!(std::fs::read_to_string(&paths[0]).unwrap(), "one\ntwo\nthree\n");

    // Convert encoding + line endings, then save
    app.execute(Cmd::SetEncoding(Encoding::Utf8Bom), &ctx);
    app.execute(Cmd::SetLineEnding(LineEnding::CrLf), &ctx);
    assert!(app.docs[0].is_dirty());
    assert!(app.save_index(&ctx, 0, false));
    let bytes = std::fs::read(&paths[0]).unwrap();
    assert!(bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(bytes.windows(2).any(|w| w == b"\r\n"));
    let (decoded, enc) = Encoding::detect_and_decode(&bytes);
    assert_eq!(enc, Encoding::Utf8Bom);
    let (normalized, le) = LineEnding::detect_and_normalize(&decoded);
    assert_eq!(le, LineEnding::CrLf);
    assert_eq!(normalized, "one\ntwo\nthree\n");

    // GB18030 conversion
    app.execute(Cmd::SetEncoding(Encoding::Gb18030), &ctx);
    app.docs[0].text.push_str("你好\n");
    app.docs[0].touch();
    assert!(app.save_index(&ctx, 0, false));
    let bytes = std::fs::read(&paths[0]).unwrap();
    let (decoded, enc) = Encoding::detect_and_decode(&bytes);
    assert_eq!(enc, Encoding::Gb18030);
    let (normalized, _) = LineEnding::detect_and_normalize(&decoded);
    assert_eq!(normalized, "one\ntwo\nthree\n你好\n");

    // Persist config/session and restore in a fresh app instance
    app.docs[1].text.push_str("!");
    app.docs[1].touch();
    app.docs[1].cursor = cursor_info(&app.docs[1].text, 2, 2);
    app.docs[0].cursor = cursor_info(&app.docs[0].text, 5, 5); // line 2, col 2
    app.active = Some(0);
    app.settings.theme = "paper".to_owned();
    app.persist_all();
    assert!(app.cfg_dir.join("settings.json").exists());
    assert!(app.cfg_dir.join("session.json").exists());

    let ctx2 = egui::Context::default();
    let mut opts = StartupOptions::default();
    opts.config_dir = Some(app.cfg_dir.clone());
    let restored = App::new_with_ctx(&ctx2, opts);
    assert_eq!(restored.docs.len(), 2);
    assert_eq!(restored.active, Some(0));
    assert_eq!(restored.docs[0].title, "a.txt");
    assert_eq!(restored.docs[0].encoding, Encoding::Gb18030);
    assert_eq!(restored.docs[0].line_ending, LineEnding::CrLf);
    assert_eq!(restored.theme.id(), "paper");
    let sel = restored.docs[0].pending_selection.expect("restored caret");
    let expected = char_at_line_col(&restored.docs[0].text, 2, 2);
    assert_eq!((sel.primary, sel.secondary, sel.focus), (expected, expected, true));
    // Unsaved edits in b.txt were not persisted (closed cleanly) -> file still original
    assert_eq!(std::fs::read_to_string(&paths[1]).unwrap(), "beta");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn line_editing_and_undo_redo() {
    let (mut app, ctx, root, _paths) = app_with_files("lines", &[("x.rs", "alpha\nbeta\ngamma\n")]);
    let caret = char_at_line_col(&app.docs[0].text, 2, 1);
    app.docs[0].cursor = cursor_info(&app.docs[0].text, caret, caret);

    app.duplicate_line(&ctx);
    assert_eq!(app.docs[0].text, "alpha\nbeta\nbeta\ngamma\n");
    assert_eq!(app.docs[0].cursor.line, 3);
    app.delete_line(&ctx);
    assert_eq!(app.docs[0].text, "alpha\nbeta\ngamma\n");

    app.perform_undo_redo(&ctx, false);
    assert_eq!(app.docs[0].text, "alpha\nbeta\nbeta\ngamma\n");
    app.perform_undo_redo(&ctx, false);
    assert_eq!(app.docs[0].text, "alpha\nbeta\ngamma\n");
    app.perform_undo_redo(&ctx, true);
    assert_eq!(app.docs[0].text, "alpha\nbeta\nbeta\ngamma\n");

    // Comment toggle on a rust file
    let (mut app, ctx, root2, _) = app_with_files("comment", &[("m.rs", "fn main() {\n    let x = 1;\n}\n")]);
    let c = char_at_line_col(&app.docs[0].text, 2, 3);
    app.docs[0].cursor = cursor_info(&app.docs[0].text, c, c);
    app.toggle_comment(&ctx);
    assert_eq!(app.docs[0].text, "fn main() {\n    // let x = 1;\n}\n");
    app.toggle_comment(&ctx);
    assert_eq!(app.docs[0].text, "fn main() {\n    let x = 1;\n}\n");

    // Multi-line comment toggle using a selection
    let text = &app.docs[0].text;
    let s = char_at_line_col(text, 1, 1);
    let e = char_at_line_col(text, 3, 2);
    app.docs[0].cursor = cursor_info(text, e, s);
    app.toggle_comment(&ctx);
    assert_eq!(app.docs[0].text, "// fn main() {\n//     let x = 1;\n// }\n");
    app.perform_undo_redo(&ctx, false);
    assert_eq!(app.docs[0].text, "fn main() {\n    let x = 1;\n}\n");

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&root2);
}

#[test]
fn find_replace_and_undo() {
    let (mut app, ctx, root, _paths) = app_with_files("find", &[("f.txt", "foo Foo foo\nbar foo\n")]);
    app.execute(Cmd::Find, &ctx);
    app.find.query = "foo".to_owned();
    app.find.match_case = true;
    app.find.mark_dirty(true);
    app.refresh_find_matches();
    assert_eq!(app.find.matches.len(), 3);
    assert_eq!(app.find.current, Some(0));
    let sel = app.docs[0].pending_selection.unwrap();
    assert_eq!((sel.primary, sel.secondary), (3, 0));

    // Manual next / previous wrap
    app.find_step(true, false);
    let sel = app.docs[0].pending_selection.unwrap();
    assert_eq!((sel.primary, sel.secondary), (11, 8));
    app.find_step(false, false);
    let sel = app.docs[0].pending_selection.unwrap();
    assert_eq!((sel.primary, sel.secondary), (3, 0));

    // Replace current
    let mut f = std::mem::take(&mut app.find);
    f.replacement = "baz".to_owned();
    app.replace_current_with(&ctx, &mut f);
    assert_eq!(app.docs[0].text, "baz Foo foo\nbar foo\n");
    assert_eq!(f.current, Some(0));
    let sel = app.docs[0].pending_selection.unwrap();
    // After replacing at 0..3, next match is at bytes 8..11
    let text = app.docs[0].text.clone();
    assert_eq!((sel.secondary, sel.primary), (crate::document::char_at_byte(&text, 8), crate::document::char_at_byte(&text, 11)));
    app.replace_all_with(&ctx, &mut f);
    assert_eq!(app.docs[0].text, "baz Foo baz\nbar baz\n");
    app.find = f;

    // Undo replace-all and replace-current
    app.perform_undo_redo(&ctx, false);
    assert_eq!(app.docs[0].text, "baz Foo foo\nbar foo\n");
    app.perform_undo_redo(&ctx, false);
    assert_eq!(app.docs[0].text, "foo Foo foo\nbar foo\n");

    // Regex capture replacement through the menu command path
    let mut f = std::mem::take(&mut app.find);
    f.query = r"(\w+) (\w+)".to_owned();
    f.use_regex = true;
    f.replacement = "$2-$1".to_owned();
    f.match_case = true;
    f.dirty = true;
    f.auto_jump = false;
    app.sync_find_local(&ctx, &mut f);
    assert_eq!(f.matches.len(), 2, "matches in both lines");
    app.replace_all_with(&ctx, &mut f);
    assert_eq!(app.docs[0].text, "Foo-foo foo\nfoo-bar\n");
    app.find = f;

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn goto_line_close_tabs_and_exit_modal() {
    let (mut app, ctx, root, _paths) = app_with_files("goto", &[("g.txt", "l1\n  l2\nl3\nl4\n")]);
    app.execute(Cmd::GoToLine, &ctx);
    assert!(matches!(app.modal, Modal::GoToLine { .. }));
    app.submit_goto("2");
    assert_eq!(app.modal, Modal::None);
    let text = app.docs[0].text.clone();
    let expected = line_char_range(&text, 1).start + 2; // first non-whitespace of line 2
    let sel = app.docs[0].pending_selection.unwrap();
    assert_eq!(sel.primary, expected);
    assert!(sel.scroll && sel.focus);

    app.execute(Cmd::GoToLine, &ctx);
    app.submit_goto("999");
    assert!(matches!(app.modal, Modal::GoToLine { error: Some(_), .. }));
    app.submit_goto("abc");
    assert!(matches!(app.modal, Modal::GoToLine { error: Some(_), .. }));
    app.modal = Modal::None;

    // New untitled doc, dirty close flow
    app.execute(Cmd::NewFile, &ctx);
    assert_eq!(app.docs.len(), 2);
    assert_eq!(app.docs[1].title, "未命名 1");
    assert_eq!(app.active, Some(1));
    app.docs[1].text.push_str("draft");
    app.docs[1].touch();
    let id = app.docs[1].id;
    app.request_close_tab(id, &ctx);
    assert_eq!(app.modal, Modal::ConfirmClose { exit: false, doc_ids: vec![id] });
    app.discard_and_close(&ctx, false, &[id]);
    assert_eq!(app.docs.len(), 1);
    assert_eq!(app.modal, Modal::None);

    // Exit with unsaved edits opens confirmation
    let c = byte_at_char(&app.docs[0].text, 0);
    app.docs[0].text.insert_str(c, "edit ");
    app.docs[0].touch();
    app.request_exit(&ctx);
    assert!(matches!(app.modal, Modal::ConfirmClose { exit: true, .. }));
    assert!(!app.allow_close);
    app.discard_and_close(&ctx, true, &app.docs.iter().map(|d| d.id).collect::<Vec<_>>());
    assert!(app.allow_close);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn workspace_tree_expands_and_ignores_noise() {
    let root = temp_dir("tree");
    let work = root.join("proj");
    write(&work.join("README.md"), b"# hi\n");
    write(&work.join("src").join("main.rs"), b"fn main() {}\n");
    write(&work.join("node_modules").join("x.js"), b"1;\n");
    write(&work.join(".hidden").join("secret.txt"), b"nope\n");

    let ctx = egui::Context::default();
    let opts = StartupOptions { paths: vec![work.clone()], config_dir: Some(root.join("cfg")), no_restore: true, ..Default::default() };
    let mut app = App::new_with_ctx(&ctx, opts);
    assert!(app.workspace.root.is_some());
    assert!(app.active.is_none(), "opening only a folder shows the welcome page");
    assert!(app.settings.show_sidebar);
    let names: Vec<String> = app.workspace.tree.iter().map(|n| n.name.clone()).collect();
    assert_eq!(names, vec!["src".to_owned(), "README.md".to_owned()]);
    let src = app.workspace.tree[0].path.clone();
    assert!(app.workspace.tree[0].children.is_none());
    app.workspace.toggle(&src);
    assert!(app.workspace.expanded.contains(&src.to_string_lossy().into_owned()));
    assert_eq!(app.workspace.tree[0].children.as_ref().unwrap()[0].name, "main.rs");
    app.workspace.toggle(&src);
    assert!(app.workspace.tree[0].children.is_none());

    // Open nested file, then save-as semantics via direct path set
    let file = work.join("src").join("main.rs");
    let idx = app.open_path_internal(&file, None, true, false).unwrap();
    assert_eq!(app.active, Some(idx));
    assert_eq!(app.docs[idx].language.id, "rust");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn demo_project_is_created_embedded() {
    let root = temp_dir("demo");
    let ctx = egui::Context::default();
    let opts = StartupOptions { config_dir: Some(root.join("cfg")), no_restore: true, ..Default::default() };
    let mut app = App::new_with_ctx(&ctx, opts);
    app.open_demo();
    assert_eq!(app.docs.len(), 3);
    assert_eq!(app.active_doc().unwrap().title, "main.rs");
    assert!(app.docs.iter().any(|d| d.title == "config.toml"));
    assert_eq!(app.workspace.root_name(), "demo");
    let demo_dir = app.cfg_dir.join("demo");
    assert!(demo_dir.join("main.rs").exists());
    assert!(demo_dir.join("README.md").exists());
    // A caret is placed on the search demo line.
    let sel = app.docs[app.active.unwrap()].pending_selection.unwrap();
    let text = &app.docs[app.active.unwrap()].text;
    let line = crate::document::line_col_at_char(text, sel.primary).0;
    assert!(text.lines().nth(line - 1).unwrap().contains("let results"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn zoom_theme_language_commands() {
    let (mut app, ctx, root, _paths) = app_with_files("cmds", &[("s.py", "print('hi')\n")]);
    assert_eq!(app.docs[0].language.id, "python");
    app.execute(Cmd::SetLanguage("rust".into()), &ctx);
    assert_eq!(app.docs[0].language.id, "rust");
    app.execute(Cmd::SetLanguage("__auto__".into()), &ctx);
    assert_eq!(app.docs[0].language.id, "python");
    app.execute(Cmd::ZoomIn, &ctx);
    assert_eq!(app.settings.font_size, 15.0);
    app.execute(Cmd::ZoomReset, &ctx);
    assert_eq!(app.settings.font_size, 14.0);
    app.execute(Cmd::SetTheme(crate::theme::ThemeId::SolarizedDark), &ctx);
    assert_eq!(app.theme, crate::theme::ThemeId::SolarizedDark);
    assert_eq!(app.theme.toggled(), crate::theme::ThemeId::SolarizedLight);
    app.execute(Cmd::ToggleWordWrap, &ctx);
    assert!(app.settings.word_wrap);
    let _ = PendingSelection::caret(0, false, false);
    let _ = std::fs::remove_dir_all(&root);
}


#[test]
fn find_scope_preserve_case_history_and_persistence() {
    let (mut app, ctx, root, _paths) = app_with_files("findplus", &[("f.txt", "foo Foo\nfoobar foo\nfoo\n")]);
    let mut f = std::mem::take(&mut app.find);
    f.open = true;
    f.replace_mode = true;
    f.query = "foo".into();
    f.replacement = "bar".into();
    f.preserve_case = true;
    f.whole_word = true;

    // Preserve case: all-lower -> lower, title -> title.
    app.replace_all_with(&ctx, &mut f);
    assert_eq!(app.docs[0].text, "bar Bar\nfoobar bar\nbar\n");
    app.perform_undo_redo(&ctx, false);
    assert_eq!(app.docs[0].text, "foo Foo\nfoobar foo\nfoo\n");

    // Scope = the whole second line ("foobar foo", chars 8..18).
    let text = app.docs[0].text.clone();
    let s = crate::document::char_at_line_col(&text, 2, 1);
    let e = crate::document::char_at_line_col(&text, 2, 11);
    assert_eq!((s, e), (8, 18));
    app.docs[0].cursor = cursor_info(&text, e, s);
    f.preserve_case = false;
    f.whole_word = false;
    f.replacement = "x".into();
    f.in_selection = false;
    f.scope = None;
    f.dirty = true;
    f.current = None;
    f.auto_jump = false;
    app.toggle_find_scope(&mut f);
    assert!(f.in_selection);
    assert_eq!(f.scope, Some((s, e)));
    app.sync_find_local(&ctx, &mut f);
    assert_eq!(f.matches, vec![(8, 11), (15, 18)]);

    // Replace all only inside the selection, and keep the scope aligned afterwards.
    app.replace_all_with(&ctx, &mut f);
    assert_eq!(app.docs[0].text, "foo Foo\nxbar x\nfoo\n");
    let (scope_start, scope_end) = f.scope.unwrap();
    assert!(f.in_selection);
    assert_eq!((scope_start, scope_end), (8, 14));
    assert_eq!(&app.docs[0].text[8..14], "xbar x");
    assert!(f.matches.is_empty());

    // Toggling scope off restores whole-document searching.
    app.toggle_find_scope(&mut f);
    assert!(!f.in_selection);
    assert_eq!(f.scope, None);

    // Escape mode + whole word / regex interplay is handled by FindState; history is committed.
    assert_eq!(f.history.first().map(String::as_str), Some("foo"));
    app.find = f;
    app.persist_all();

    let ctx2 = egui::Context::default();
    let opts = StartupOptions { config_dir: Some(app.cfg_dir.clone()), no_restore: true, ..Default::default() };
    let restored = App::new_with_ctx(&ctx2, opts);
    assert_eq!(restored.find.history.first().map(String::as_str), Some("foo"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn goto_supports_columns_percent_and_relative_offsets() {
    let (mut app, ctx, root, _paths) = app_with_files("gotoplus", &[("g.txt", "one\n  two\nthree four\nfive\n")]);
    app.execute(Cmd::GoToLine, &ctx);
    assert!(matches!(app.modal, Modal::GoToLine { .. }));

    app.submit_goto("3:7");
    assert_eq!(app.modal, Modal::None);
    let text = app.docs[0].text.clone();
    let expected = char_at_line_col(&text, 3, 7);
    let sel = app.docs[0].pending_selection.unwrap();
    assert_eq!((sel.primary, sel.secondary), (expected, expected));
    assert_eq!((app.docs[0].cursor.line, app.docs[0].cursor.col), (3, 7));

    // 50% of 5 logical lines (4 newlines + trailing empty line) -> line 3.
    app.execute(Cmd::GoToLine, &ctx);
    app.submit_goto("50%");
    let range = line_char_range(&text, 2);
    assert_eq!(app.docs[0].pending_selection.unwrap().primary, range.start);

    // Relative offset from the current (line 3) with an explicit column.
    app.execute(Cmd::GoToLine, &ctx);
    app.submit_goto("+1:3");
    let line4_start = line_char_range(&text, 3).start;
    assert_eq!(app.docs[0].pending_selection.unwrap().primary, line4_start + 2);
    assert_eq!(app.docs[0].cursor.line, 4);

    // Column-only on the current line, then clamping relative move.
    app.execute(Cmd::GoToLine, &ctx);
    app.submit_goto(":2");
    assert_eq!(app.docs[0].pending_selection.unwrap().primary, line4_start + 1);
    app.execute(Cmd::GoToLine, &ctx);
    app.submit_goto("-99");
    assert_eq!(app.docs[0].pending_selection.unwrap().primary, 0);

    // Invalid forms keep the modal open with a helpful error.
    app.execute(Cmd::GoToLine, &ctx);
    app.submit_goto("0:2");
    assert!(matches!(app.modal, Modal::GoToLine { error: Some(_), .. }));
    app.submit_goto("150%");
    assert!(matches!(app.modal, Modal::GoToLine { error: Some(_), .. }));
    app.modal = Modal::None;
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn find_in_files_runs_in_background_and_jumps_to_match() {
    let (mut app, ctx, root, paths) = app_with_files(
        "fifapp",
        &[("a.rs", "fn main() {\n    let needle = 1;\n}\n"), ("b.md", "needle and NEEDLE\n")],
    );
    let work = paths[0].parent().unwrap().to_path_buf();
    app.workspace = Workspace::open(work.clone(), &[]);
    app.execute(Cmd::FindInFiles, &ctx);
    assert!(matches!(app.modal, Modal::FindInFiles));
    assert_eq!(app.find_in_files.folder.as_deref(), Some(work.as_path()));

    app.find_in_files.query = "needle".into();
    app.find_in_files.match_case = true;
    assert!(app.find_in_files.start(&ctx));
    for _ in 0..400 {
        app.find_in_files.poll();
        if !app.find_in_files.running {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!app.find_in_files.running);
    assert!(app.find_in_files.error.is_none());
    assert_eq!(app.find_in_files.files_matched, 2);
    assert_eq!(app.find_in_files.results.len(), 2);

    let m = app.find_in_files.results.iter().find(|m| m.path.ends_with("b.md")).unwrap().clone();
    assert_eq!((m.line, m.col, m.len), (1, 0, 6));
    app.open_find_in_files_result(&ctx, &m.path, m.line, m.col, m.len);
    assert_eq!(app.modal, Modal::None);
    assert_eq!(app.active_doc().unwrap().title, "b.md");
    let sel = app.active_doc().unwrap().pending_selection.unwrap();
    let text = app.active_doc().unwrap().text.clone();
    assert_eq!(&text[byte_at_char(&text, sel.secondary)..byte_at_char(&text, sel.primary)], "needle");
    assert_eq!(app.docs[app.active.unwrap()].cursor.line, 1);

    // Invalid regex in Find in Files reports an error instead of panicking.
    app.execute(Cmd::FindInFiles, &ctx);
    let st = &mut app.find_in_files;
    st.folder = Some(work);
    st.query = "(".into();
    st.use_regex = true;
    assert!(st.start(&ctx));
    for _ in 0..400 {
        app.find_in_files.poll();
        if !app.find_in_files.running {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.find_in_files.error.is_some());
    app.modal = Modal::None;
    let _ = std::fs::remove_dir_all(&root);
}
