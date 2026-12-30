use std::path::{Path, PathBuf};

pub const IO_CRATES: &[&str] = &[
    "async-std",
    "attohttpc",
    "command-group",
    "curl",
    "duct",
    "hyper",
    "interprocess",
    "isahc",
    "libc",
    "mio",
    "native-tls",
    "nix",
    "openssl",
    "reqwest",
    "rustix",
    "rustls",
    "smol",
    "socket2",
    "subprocess",
    "surf",
    "tokio",
    "tungstenite",
    "ureq",
];

const PATHS: [&[&str]; 3] = [&["std", "process"], &["std", "net"], &["std", "os", "unix", "net"]];

pub const SOCKETS: [&str; 6] = ["TcpStream", "TcpListener", "UdpSocket", "UnixStream", "UnixListener", "UnixDatagram"];

pub fn is_io_crate(name: &str) -> bool {
    IO_CRATES.contains(&name)
}

pub fn blank(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    let blanked = |out: &mut String, from: usize, to: usize| {
        for c in chars.get(from..to.min(chars.len())).unwrap_or_default() {
            out.push(if *c == '\n' { '\n' } else { ' ' });
        }
    };
    while let Some(&c) = chars.get(i) {
        let next = chars.get(i + 1).copied();
        let prev_ident = i > 0 && chars.get(i - 1).is_some_and(|p| p.is_alphanumeric() || *p == '_');
        if c == '/' && next == Some('/') {
            let end = chars.iter().skip(i).position(|c| *c == '\n').map_or(chars.len(), |n| i + n);
            blanked(&mut out, i, end);
            i = end;
        } else if c == '/' && next == Some('*') {
            let (mut depth, mut j) = (0usize, i);
            while j < chars.len() {
                match (chars.get(j), chars.get(j + 1)) {
                    (Some('/'), Some('*')) => {
                        depth += 1;
                        j += 2;
                    }
                    (Some('*'), Some('/')) => {
                        depth = depth.saturating_sub(1);
                        j += 2;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => j += 1,
                }
            }
            blanked(&mut out, i, j);
            i = j;
        } else if !prev_ident && (c == 'r' || (c == 'b' && next == Some('r'))) && raw_start(&chars, i).is_some() {
            let (open, hashes) = raw_start(&chars, i).unwrap_or((i, 0));
            let mut j = open + 1;
            while j < chars.len() {
                if chars.get(j) == Some(&'"') && (1..=hashes).all(|h| chars.get(j + h) == Some(&'#')) {
                    j += hashes + 1;
                    break;
                }
                j += 1;
            }
            blanked(&mut out, i, j);
            i = j;
        } else if c == '"' || (c == 'b' && next == Some('"') && !prev_ident) {
            let mut j = if c == 'b' { i + 2 } else { i + 1 };
            while j < chars.len() {
                match chars.get(j) {
                    Some('\\') => j += 2,
                    Some('"') => {
                        j += 1;
                        break;
                    }
                    _ => j += 1,
                }
            }
            blanked(&mut out, i, j);
            i = j;
        } else if c == '\'' || (c == 'b' && next == Some('\'') && !prev_ident) {
            let start = if c == 'b' { i + 1 } else { i };
            match char_end(&chars, start) {
                Some(end) => {
                    blanked(&mut out, i, end);
                    i = end;
                }
                None => {
                    out.push(c);
                    i += 1;
                }
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn raw_start(chars: &[char], i: usize) -> Option<(usize, usize)> {
    let mut j = if chars.get(i) == Some(&'b') { i + 2 } else { i + 1 };
    let mut hashes = 0;
    while chars.get(j) == Some(&'#') {
        hashes += 1;
        j += 1;
    }
    (chars.get(j) == Some(&'"')).then_some((j, hashes))
}

fn char_end(chars: &[char], i: usize) -> Option<usize> {
    match chars.get(i + 1)? {
        '\\' => {
            let close = match chars.get(i + 2)? {
                'u' if chars.get(i + 3) == Some(&'{') => (i + 4..i + 12).find(|j| chars.get(*j) == Some(&'}'))?.saturating_add(1),
                'x' => i + 5,
                'n' | 'r' | 't' | '\\' | '0' | '\'' | '"' => i + 3,
                _ => return None,
            };
            (chars.get(close) == Some(&'\'')).then_some(close + 1)
        }
        _ => (chars.get(i + 2) == Some(&'\'')).then_some(i + 3),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Name(String),
    Path,
    Open,
    Close,
    Comma,
    Star,
    Other,
}

fn tokens(blanked: &str) -> Vec<(Token, usize)> {
    let chars: Vec<char> = blanked.chars().collect();
    let (mut out, mut line, mut i) = (Vec::new(), 1usize, 0usize);
    while let Some(&c) = chars.get(i) {
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while chars.get(i).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
                i += 1;
            }
            out.push((Token::Name(chars.get(start..i).unwrap_or_default().iter().collect()), line));
        } else if c == ':' && chars.get(i + 1) == Some(&':') {
            out.push((Token::Path, line));
            i += 2;
        } else {
            out.push((
                match c {
                    '{' => Token::Open,
                    '}' => Token::Close,
                    ',' => Token::Comma,
                    '*' => Token::Star,
                    _ => Token::Other,
                },
                line,
            ));
            i += 1;
        }
    }
    out
}

const MAX_DEPTH: usize = 32;

fn tree(
    tokens: &[(Token, usize)],
    mut at: usize,
    prefix: Vec<String>,
    depth: usize,
    budget: &mut usize,
    cut: &mut bool,
) -> (Vec<Vec<String>>, usize) {
    let mut path = prefix;
    loop {
        if *budget == 0 || depth > MAX_DEPTH {
            *cut = true;
            return (vec![path], at);
        }
        *budget -= 1;
        match tokens.get(at).map(|(t, _)| t) {
            Some(Token::Name(n)) => {
                path.push(n.clone());
                at += 1;
            }
            Some(Token::Open) => {
                let mut all = Vec::new();
                at += 1;
                loop {
                    match tokens.get(at).map(|(t, _)| t) {
                        Some(Token::Close) => return (all, at + 1),
                        Some(Token::Comma) => at += 1,
                        None => return (all, at),
                        Some(_) => {
                            let (paths, end) = tree(tokens, at, path.clone(), depth + 1, budget, cut);
                            all.extend(paths);
                            at = end.max(at + 1);
                        }
                    }
                }
            }
            Some(Token::Star) => {
                path.push("*".into());
                return (vec![path], at + 1);
            }
            _ => return (vec![path], at),
        }
        match tokens.get(at).map(|(t, _)| t) {
            Some(Token::Path) => at += 1,
            Some(Token::Name(a)) if a == "as" => {
                path.push("as".into());
                return (vec![path], at + 2);
            }
            _ => return (vec![path], at),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Brings {
    Path,
    Glob,
    Renamed,
}

fn stem(path: &[String]) -> (&[String], Brings) {
    let (rest, brings) = match path.split_last() {
        Some((last, rest)) if last == "*" => (rest, Brings::Glob),
        Some((last, rest)) if last == "as" => (rest, Brings::Renamed),
        _ => (path, Brings::Path),
    };
    match rest.split_last() {
        Some((last, before)) if last == "self" => (before, brings),
        _ => (rest, brings),
    }
}

fn refused(stem: &[String]) -> bool {
    PATHS.iter().any(|f| stem.len() >= f.len() && stem.iter().zip(f.iter()).all(|(a, b)| a == b))
}

fn leads_to(stem: &[String]) -> Option<String> {
    PATHS.iter().find(|f| stem.len() < f.len() && stem.iter().zip(f.iter()).all(|(a, b)| a == b)).map(|f| f.join("::"))
}

fn judge(path: &[String]) -> Option<String> {
    let (stem, brings) = stem(path);
    let shown = path.iter().filter(|s| *s != "as").cloned().collect::<Vec<_>>().join("::");
    if refused(stem) {
        return Some(shown);
    }
    let reached = leads_to(stem)?;
    Some(match brings {
        Brings::Renamed => format!("{} renamed, which hides its paths from this check", stem.join("::")),
        Brings::Glob => format!("{shown}, a glob that reaches {reached}"),
        Brings::Path => format!("{shown} brought in by name, which reaches {reached}"),
    })
}

pub fn findings(source: &str) -> Vec<String> {
    let tokens = tokens(&blank(source));
    let mut out = Vec::new();
    let mut budget = tokens.len().saturating_mul(4).saturating_add(64);
    let mut i = 0;
    while let Some((token, line)) = tokens.get(i) {
        match token {
            Token::Name(n) if SOCKETS.contains(&n.as_str()) => out.push(format!("line {line}: the socket type {n}")),
            Token::Name(n) if n == "std" && matches!(tokens.get(i + 1), Some((Token::Name(a), _)) if a == "as") => {
                out.push(format!("line {line}: std renamed, which hides its paths from this check"));
            }
            Token::Name(n) if n == "std" && tokens.get(i + 1).map(|(t, _)| t) == Some(&Token::Path) => {
                let mut cut = false;
                let (paths, end) = tree(&tokens, i, Vec::new(), 0, &mut budget, &mut cut);
                out.extend(paths.iter().filter_map(|p| judge(p)).map(|f| format!("line {line}: {f}")));
                if cut {
                    out.push(format!("line {line}: a path too long or too deeply nested to follow"));
                }
                i = end.max(i + 1);
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct Limits {
    source: u64,
    total: u64,
}

const LIMITS: Limits = Limits { source: 16 * 1024 * 1024, total: 256 * 1024 * 1024 };

const PLAIN: &str = "a source of the interface is a plain file";

#[derive(Debug, Clone, Copy)]
enum Entry {
    Source(u64),
    Link,
    NotPlain,
}

fn entries(dir: &Path) -> Result<Vec<(PathBuf, Entry)>, String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))? {
            let entry = entry.map_err(|e| format!("{}: {e}", d.display()))?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| format!("{}: {e}", path.display()))?;
            if kind.is_symlink() {
                out.push((path, Entry::Link));
            } else if kind.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "rs") {
                if kind.is_file() {
                    let size = entry.metadata().map_err(|e| format!("{}: {e}", path.display()))?.len();
                    out.push((path, Entry::Source(size)));
                } else {
                    out.push((path, Entry::NotPlain));
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn read_capped(reader: impl std::io::Read, size: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    reader.take(size.saturating_add(1)).read_to_end(&mut bytes)?;
    Ok((u64::try_from(bytes.len()).unwrap_or(u64::MAX) <= size).then_some(bytes))
}

pub fn scan(dir: &Path) -> Result<Vec<String>, String> {
    scan_within(dir, LIMITS)
}

fn scan_within(dir: &Path, limits: Limits) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut read = 0u64;
    for (file, entry) in entries(dir)? {
        let rel = file.strip_prefix(dir).unwrap_or(&file).display().to_string();
        let size = match entry {
            Entry::Link => {
                out.push(format!("{rel}: a symbolic link, which this check never follows; {PLAIN}"));
                continue;
            }
            Entry::NotPlain => {
                out.push(format!("{rel}: not a plain file, which this check never opens; {PLAIN}"));
                continue;
            }
            Entry::Source(size) => size,
        };
        if size > limits.source {
            out.push(format!("{rel}: {size} bytes, over the {} bytes one source may have, so this check does not read it", limits.source));
            continue;
        }
        if size > limits.total.saturating_sub(read) {
            out.push(format!("{rel}: not read, as it would take this check past the {} bytes it reads from one crate's sources", limits.total));
            continue;
        }
        let opened = std::fs::File::open(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let bytes = read_capped(opened, size).map_err(|e| format!("{}: {e}", file.display()))?;
        let taken = bytes.as_ref().map_or(size.saturating_add(1), |b| u64::try_from(b.len()).unwrap_or(u64::MAX));
        read = read.saturating_add(taken);
        let Some(bytes) = bytes else {
            out.push(format!("{rel}: grew past its listed {size} bytes while this check read it, so it is not scanned"));
            continue;
        };
        let text = String::from_utf8(bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        out.extend(
            findings(&text)
                .into_iter()
                .map(|f| format!("{rel} {f}: the interface holds no process or network code; the host does it through Services")),
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_out_paths_and_socket_types_are_found_with_their_lines() {
        let source = "fn a() {\n    let _ = std::process::Command::new(\"ls\");\n}\nfn b(s: TcpStream) {}\nuse std :: net :: SocketAddr;\nuse std::os::unix::net::UnixStream as U;\n";
        let found = findings(source);
        assert_eq!(
            found,
            vec![
                "line 2: std::process::Command::new",
                "line 4: the socket type TcpStream",
                "line 5: std::net::SocketAddr",
                "line 6: std::os::unix::net::UnixStream",
            ]
        );
    }

    #[test]
    fn grouped_imports_are_expanded() {
        assert_eq!(findings("use std::{io, net::Ipv4Addr};"), vec!["line 1: std::net::Ipv4Addr"]);
        assert_eq!(findings("use std::{\n    fmt,\n    process,\n};"), vec!["line 1: std::process"]);
        assert_eq!(findings("use std::{os::{unix::{net::{self}}}, sync::Arc};"), vec!["line 1: std::os::unix::net::self"]);
        assert_eq!(findings("use std::{io::{Read, Write}, sync::{Arc, Mutex}};"), Vec::<String>::new());
        assert_eq!(findings("use std::process::*;"), vec!["line 1: std::process::*"]);
    }

    #[test]
    fn globs_and_modules_on_the_way_to_a_refused_path_are_found() {
        assert_eq!(findings("use std::net::*;"), vec!["line 1: std::net::*"]);
        assert_eq!(findings("use std::{io, net::*};"), vec!["line 1: std::net::*"]);
        assert_eq!(findings("use std::*;"), vec!["line 1: std::*, a glob that reaches std::process"]);
        assert_eq!(findings("use std::{*};"), vec!["line 1: std::*, a glob that reaches std::process"]);
        assert_eq!(
            findings("use std::os::*; fn f(_: unix::net::UnixListener) {}"),
            vec!["line 1: std::os::*, a glob that reaches std::os::unix::net", "line 1: the socket type UnixListener"]
        );
        assert_eq!(findings("use std::{os::{unix::*}};"), vec!["line 1: std::os::unix::*, a glob that reaches std::os::unix::net"]);
        assert_eq!(findings("use std::os; os::unix::net::X;"), vec!["line 1: std::os brought in by name, which reaches std::os::unix::net"]);
        assert_eq!(findings("use std::os::{self};"), vec!["line 1: std::os::self brought in by name, which reaches std::os::unix::net"]);
        assert_eq!(findings("use std::os as o;"), vec!["line 1: std::os renamed, which hides its paths from this check"]);
        assert_eq!(findings("use std::os::unix::{self as u};"), vec!["line 1: std::os::unix renamed, which hides its paths from this check"]);
        assert_eq!(findings("use std::{net as n};"), vec!["line 1: std::net"]);
        assert_eq!(findings("use std::collections::*; use std::os::unix::fs::PermissionsExt; use std::{fmt, io::*};"), Vec::<String>::new());
    }

    #[test]
    fn strings_characters_and_comments_are_blanked_and_lifetimes_kept() {
        let source = r##"
            // std::process::Command in a comment
            /* std::net /* nested */ TcpStream */
            /// TcpListener in a doc comment
            fn f<'a>(x: &'a str) -> &'a str { let _ = ('"', '\'', b'x', '\u{1F600}'); "std::net::TcpStream" }
            const R: &str = r#"std::process "quoted" UnixStream"#;
            const B: &[u8] = b"UdpSocket";
            const BR: &[u8] = br"UdpSocket";
        "##;
        assert_eq!(findings(source), Vec::<String>::new());
        let blanked = blank("let s = \"a\nb\"; std::net::X");
        assert_eq!(blanked.lines().count(), 2, "line breaks are kept");
        assert_eq!(findings("let s = \"a\nb\"; std::net::X"), vec!["line 2: std::net::X"]);
        assert_eq!(findings("let br = 1; let r = br; std::process::exit(0)"), vec!["line 1: std::process::exit"]);
    }

    #[test]
    fn an_escaped_quote_ends_its_character_and_a_renamed_std_is_found() {
        assert_eq!(findings("let q = ['\\'','\"']; std::process::exit(0); let s = \"x\";"), vec!["line 1: std::process::exit"]);
        assert_eq!(findings("let c = '\\u{1F600}'; let s = \"std::net\"; std::net::X"), vec!["line 1: std::net::X"]);
        assert_eq!(findings("use std as s; s::process::exit(0);"), vec!["line 1: std renamed, which hides its paths from this check"]);
        assert_eq!(findings("extern crate std as x;"), vec!["line 1: std renamed, which hides its paths from this check"]);
        assert_eq!(findings("use std::{self as s, io}; s::process::exit(0);"), vec!["line 1: std renamed, which hides its paths from this check"]);
        assert_eq!(findings("use std::fmt::{self as f, Result as FmtResult};"), Vec::<String>::new());
        assert_eq!(findings("let q = ['\\x41','\"']; std::process::exit(0); let s = \"x\";"), vec!["line 1: std::process::exit"]);
        assert_eq!(findings("let b = b'\\x7f'; let s = \"std::net\"; std::net::X"), vec!["line 1: std::net::X"]);
    }

    #[test]
    fn a_damaged_file_never_hangs_the_scan_and_fails_closed() {
        let deep = format!("use std::{}", "{a::".repeat(10_000));
        assert!(findings(&deep).iter().any(|f| f.contains("too deeply nested")), "a path the scan cannot follow is a finding");
        let _ = findings("use std::{{{{{{{{{{");
        let _ = findings("'");
        let _ = findings("r#\"never closed");
        let _ = findings("/* never closed");
    }

    fn scan_in_time(dir: &Path) -> Result<Vec<String>, String> {
        let (send, answer) = std::sync::mpsc::channel();
        let dir = dir.to_path_buf();
        std::thread::spawn(move || send.send(scan(&dir)));
        answer.recv_timeout(std::time::Duration::from_secs(60)).expect("the scan hung")
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_is_a_finding_and_never_followed() {
        let src = crate::util::Scratch::new("shell-io-file-link").unwrap();
        let outside = crate::util::Scratch::new("shell-io-file-link-outside").unwrap();
        src.file("lib.rs", "pub fn draw() {}\n").unwrap();
        outside.file("far.rs", "fn f(_: TcpStream) {}\n").unwrap();
        std::os::unix::fs::symlink(outside.path.join("far.rs"), src.path.join("near.rs")).unwrap();
        assert_eq!(scan_in_time(&src.path), Ok(vec![format!("near.rs: a symbolic link, which this check never follows; {PLAIN}")]));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_loop_is_a_finding_and_never_followed() {
        let src = crate::util::Scratch::new("shell-io-folder-loop").unwrap();
        src.file("panel/mod.rs", "pub fn draw() {}\n").unwrap();
        std::os::unix::fs::symlink(&src.path, src.path.join("panel").join("again")).unwrap();
        assert_eq!(
            scan_in_time(&src.path),
            Ok(vec![format!("{}: a symbolic link, which this check never follows; {PLAIN}", Path::new("panel").join("again").display())])
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_named_as_a_source_is_a_finding_and_never_opened() {
        let src = crate::util::Scratch::new("shell-io-pipe").unwrap();
        src.file("lib.rs", "pub fn draw() {}\n").unwrap();
        for name in ["queue.rs", "notes"] {
            let made = std::process::Command::new("mkfifo").arg(src.path.join(name)).status().unwrap();
            assert!(made.success(), "mkfifo {name}");
        }
        assert_eq!(scan_in_time(&src.path), Ok(vec![format!("queue.rs: not a plain file, which this check never opens; {PLAIN}")]));
    }

    #[test]
    fn a_source_over_the_limit_is_a_finding_and_not_read() {
        let src = crate::util::Scratch::new("shell-io-over-limit").unwrap();
        let size = 16 * 1024 * 1024 + 1;
        std::fs::File::create(src.path.join("huge.rs")).unwrap().set_len(size).unwrap();
        src.file("lib.rs", "use std::net::TcpStream;\n").unwrap();
        assert_eq!(
            scan_in_time(&src.path),
            Ok(vec![
                format!("huge.rs: {size} bytes, over the 16777216 bytes one source may have, so this check does not read it"),
                "lib.rs line 1: std::net::TcpStream: the interface holds no process or network code; the host does it through Services".to_string(),
            ])
        );
    }

    #[test]
    fn the_gate_scans_with_16_mib_a_source_and_256_mib_in_all() {
        assert_eq!((LIMITS.source, LIMITS.total), (16 * 1024 * 1024, 256 * 1024 * 1024));
    }

    #[test]
    fn a_source_past_the_total_is_a_finding_and_not_read() {
        let src = crate::util::Scratch::new("shell-io-total").unwrap();
        let line = "use std::net::TcpStream;\n";
        for name in ["a.rs", "c.rs", "d.rs"] {
            src.file(name, line).unwrap();
        }
        src.file("b.rs", &" ".repeat(41)).unwrap();
        let said = ": the interface holds no process or network code; the host does it through Services";
        let limits = Limits { source: 40, total: 2 * line.len() as u64 };
        assert_eq!(
            scan_within(&src.path, limits),
            Ok(vec![
                format!("a.rs line 1: std::net::TcpStream{said}"),
                "b.rs: 41 bytes, over the 40 bytes one source may have, so this check does not read it".to_string(),
                format!("c.rs line 1: std::net::TcpStream{said}"),
                format!("d.rs: not read, as it would take this check past the {} bytes it reads from one crate's sources", limits.total),
            ])
        );
    }

    #[test]
    fn a_read_stops_one_byte_past_the_listed_size() {
        assert_eq!(read_capped(&b"abcd"[..], 4).unwrap(), Some(b"abcd".to_vec()));
        assert_eq!(read_capped(&b"abc"[..], 4).unwrap(), Some(b"abc".to_vec()));
        assert_eq!(read_capped(&b"abcde"[..], 4).unwrap(), None);
        assert_eq!(read_capped(std::io::repeat(b'x'), 4).unwrap(), None);
    }

    #[test]
    fn process_and_network_crates_are_known() {
        for name in ["tokio", "reqwest", "libc", "rustix", "socket2", "mio", "nix"] {
            assert!(is_io_crate(name), "{name}");
        }
        for name in ["egui", "serde_json", "log", "zeroize"] {
            assert!(!is_io_crate(name), "{name}");
        }
    }

    #[test]
    fn the_interface_holds_no_process_or_network_code() {
        let crates = crate::layers::interface_crates();
        assert!(crates.contains(&crate::layers::SHELL) && crates.contains(&crate::layers::SHELL_API), "{crates:?}");
        assert_eq!(crate::layers::interface_findings(&crate::util::root().join("crates")).unwrap(), Vec::<String>::new());
    }
}
