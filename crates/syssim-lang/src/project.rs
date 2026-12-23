//! Resolve project-relative imports without giving the string compiler filesystem access.
use super::*;
use std::path::{Component, Path, PathBuf};
pub trait FileResolver {
    fn read(&self, relative: &Path) -> R<String>;
}
#[cfg(not(target_arch = "wasm32"))]
pub struct Disk(pub PathBuf);
#[cfg(not(target_arch = "wasm32"))]
impl FileResolver for Disk {
    fn read(&self, path: &Path) -> R<String> {
        let root = self.0.canonicalize().map_err(|e| e.to_string())?;
        let full = root.join(path).canonicalize().map_err(|_| "missing file")?;
        if !full.starts_with(&root) || !full.is_file() {
            return Err("outside project or not a regular file".into());
        }
        read_text(full).map_err(|e| e.to_string())
    }
}
#[derive(Default)]
pub struct Document {
    pub text: String,
    pub files: Vec<PathBuf>,
    // Byte ranges in the flattened document, mapped to original source locations.
    spans: Vec<(usize, usize, PathBuf, usize, usize)>,
}
impl Document {
    fn append(&mut self, path: &Path, src: &str, start: usize, end: usize) {
        if end <= start {
            return;
        }
        let prefix = &src[..start];
        self.spans.push((
            self.text.len(),
            self.text.len() + end - start,
            path.into(),
            prefix.matches('\n').count(),
            prefix.rsplit('\n').next().unwrap_or("").chars().count(),
        ));
        self.text.push_str(&src[start..end])
    }
    pub fn origin(&self, offset: usize) -> Option<(&Path, usize, usize)> {
        let (a, b, file, line, col) = self
            .spans
            .iter()
            .rev()
            .find(|(a, b, ..)| *a <= offset && offset <= *b)?;
        let part = self.text.get(*a..offset.min(*b))?;
        let n = part.matches('\n').count();
        Some((
            file,
            line + n,
            part.rsplit('\n').next()?.chars().count() + if n == 0 { *col } else { 0 },
        ))
    }
    pub fn remap(&self, err: &str, label: &str) -> Option<String> {
        let mut fields = err
            .strip_prefix(label)?
            .strip_prefix(':')?
            .splitn(3, [':', ' ']);
        let row = fields.next()?.parse::<usize>().ok()?.checked_sub(1)?;
        let col = fields.next()?.parse::<usize>().ok()?.checked_sub(1)?;
        let start = self
            .text
            .split_inclusive('\n')
            .take(row)
            .map(str::len)
            .sum::<usize>();
        let offset = start
            + self
                .text
                .get(start..)?
                .chars()
                .take(col)
                .map(char::len_utf8)
                .sum::<usize>();
        let (file, l, c) = self.origin(offset)?;
        Some(format!(
            "{}:{}:{} {}",
            file.display(),
            l + 1,
            c + 1,
            fields.next()?
        ))
    }
}
fn normalize(base: &Path, raw: &str) -> R<PathBuf> {
    if raw.contains([':', '\\', '\0']) || raw.starts_with('/') {
        return Err("absolute or invalid import".into());
    }
    let mut path = base.to_owned();
    for c in Path::new(raw).components() {
        match c {
            Component::Normal(x) => path.push(x),
            Component::CurDir => (),
            Component::ParentDir if path.pop() => (),
            _ => return Err("import escapes project".into()),
        }
    }
    Ok(path)
}
struct Loader<'a> {
    fs: &'a dyn FileResolver,
    stack: Vec<PathBuf>,
    bytes: usize,
    doc: Document,
}
impl Loader<'_> {
    fn expand(&mut self, path: PathBuf) -> R<()> {
        if let Some(n) = self.stack.iter().position(|p| p == &path) {
            let chain = self.stack[n..]
                .iter()
                .chain([&path])
                .map(|p| p.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" -> ");
            return Err(format!("E013 circular import {chain}"));
        }
        if self.stack.len() > 16 || self.doc.files.len() >= 1024 {
            return Err("E014 import depth or file count exceeded".into());
        }
        let src = self
            .fs
            .read(&path)
            .map_err(|e| format!("E014 {} {e}", path.display()))?;
        self.bytes += src.len();
        if self.bytes > INPUT_LIMIT {
            return Err("E014 expanded input exceeds 16 MiB".into());
        }
        let file = path.to_string_lossy();
        let tokens = Parser::new((&file, &src))?.tokens;
        let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("");
        let wrapper = match ext {
            "infra" => "cluster",
            "prof" => "profile",
            _ => "",
        };
        let mut level = 0usize;
        let mut imports = Vec::new();
        let mut outer = None;
        let mut i = 0;
        while i + 1 < tokens.len() {
            let t = tokens[i];
            if level == 0
                && !wrapper.is_empty()
                && t.v == wrapper
                && tokens.get(i + 2).is_some_and(|x| x.v == "{")
            {
                outer = Some((t.pos, tokens[i + 2].pos + 1));
            }
            if t.v == "import" && src[t.pos..].starts_with("import") && tokens[i + 1].v != ":" {
                let next = tokens[i + 1];
                if level > usize::from(!wrapper.is_empty()) || !src[next.pos..].starts_with('"') {
                    return Err(t.err("E014", "expected top-level quoted import"));
                }
                let child = normalize(path.parent().unwrap_or(Path::new("")), next.v)
                    .map_err(|e| t.err("E014", &e))?;
                if child.extension() != path.extension() || !matches!(ext, "infra" | "prof" | "op")
                {
                    return Err(t.err("E014", "expected matching file extension"));
                }
                imports.push((t, next.pos + next.v.len() + 2, child));
                i += 2;
                continue;
            }
            if src[t.pos..].starts_with('{') {
                level += 1
            } else if src[t.pos..].starts_with('}') {
                level = level.saturating_sub(1)
            }
            i += 1;
        }
        let nested = !self.stack.is_empty();
        self.stack.push(path.clone());
        self.doc.files.push(path.clone());
        let mut start = 0;
        let mut end = src.len();
        if let Some((head, body)) = outer {
            if nested {
                let close = tokens[tokens.len() - 2];
                if close.v != "}" || level != 0 {
                    return Err(close.err("E014", "incomplete module wrapper"));
                }
                end = close.pos;
            } else if imports.first().is_some_and(|(t, ..)| t.pos < head) {
                self.doc.append(&path, &src, head, body);
                self.doc.text.push('\n');
            }
        }
        for (t, after, child) in imports {
            if let Some((head, body)) = outer {
                if (nested || start > 0) && start <= head && head < t.pos {
                    start = body
                }
            }
            self.doc.append(&path, &src, start, t.pos);
            self.doc.text.push('\n');
            self.expand(child).map_err(|e| {
                if e.starts_with("E013 ") || e.starts_with("E014 ") {
                    t.err(&e[..4], &e[5..])
                } else {
                    e
                }
            })?;
            self.doc.text.push('\n');
            start = after;
        }
        if let Some((head, body)) = outer {
            if start <= head && (nested || start > 0) {
                start = body
            }
        }
        self.doc.append(&path, &src, start, end);
        self.stack.pop();
        Ok(())
    }
}
pub fn resolve(fs: &dyn FileResolver, entry: &str) -> R<Document> {
    let mut loader = Loader {
        fs,
        stack: vec![],
        bytes: 0,
        doc: Document::default(),
    };
    let path = normalize(Path::new(""), entry).map_err(|e| format!("E014 {e}"))?;
    loader.expand(path)?;
    Ok(loader.doc)
}
#[cfg(not(target_arch = "wasm32"))]
pub fn open(path: &Path) -> R<Document> {
    let file = path
        .file_name()
        .and_then(|p| p.to_str())
        .ok_or("E014 invalid filename")?;
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut d = resolve(&Disk(root.to_owned()), file)?;
    for f in &mut d.files {
        *f = root.join(&*f)
    }
    for (_, _, f, ..) in &mut d.spans {
        *f = root.join(&*f)
    }
    Ok(d)
}
pub fn compile_documents(i: &Document, p: Option<&Document>, o: Option<&Document>) -> R<SysSimIr> {
    compile(
        ("infra", &i.text),
        p.map(|d| ("prof", d.text.as_str())),
        o.map(|d| ("op", d.text.as_str())),
    )
    .map_err(|e| {
        i.remap(&e, "infra")
            .or_else(|| p?.remap(&e, "prof"))
            .or_else(|| o?.remap(&e, "op"))
            .unwrap_or(e)
    })
}

/// Canonical layout shares the lexer with the compiler. Non-token gaps contain trivia.
pub fn format_source(src: &str) -> R<String> {
    let tokens = Parser::new(("source", src))?.tokens;
    let mut output = String::new();
    let mut previous = "";
    let mut end = 0;
    let mut depth = 0usize;
    let newline = |out: &mut String| {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n')
        }
    };
    let mut skip = 0;
    for (i, &t) in tokens.iter().enumerate() {
        let mut gap = &src[end..t.pos];
        while !gap.is_empty() {
            let trimmed =
                gap.trim_start_matches(|c: char| c.is_whitespace() || c == ',' || c == ';');
            if gap[..gap.len() - trimmed.len()].contains('\n') {
                newline(&mut output)
            }
            if trimmed.is_empty() {
                break;
            }
            let block = trimmed.starts_with("/*");
            let len = if block {
                trimmed.find("*/").map_or(trimmed.len(), |p| p + 2)
            } else {
                trimmed.find('\n').unwrap_or(trimmed.len())
            };
            if output.is_empty() || output.ends_with('\n') {
                output.push_str(&"  ".repeat(depth))
            } else {
                output.push(' ')
            }
            output.push_str(trimmed[..len].trim_end());
            newline(&mut output);
            gap = &trimmed[len..];
            previous = "";
        }
        if t.v.is_empty() {
            break;
        }
        let quoted = src[t.pos..].starts_with('"');
        end = t.pos + t.v.len() + if quoted { 2 } else { 0 };
        if !quoted
            && tokens.get(i + 1).is_some_and(|x| x.v == ":")
            && tokens.get(i + 2).is_some_and(|x| {
                matches!(
                    (t.v, x.v),
                    ("pool_reconnect", "0us")
                        | ("pool_discipline", "fifo")
                        | ("max_in_flight", "0")
                )
            })
        {
            skip = 3;
        }
        if !quoted
            && matches!(
                t.v,
                "pool_acquire_timeout" | "offline_latency" | "client_timeout"
            )
            && tokens.get(i + 1).is_some_and(|x| x.v == ":")
            && tokens.get(i + 2).is_some_and(|x| {
                x.quantity("us") == Ok(0) || (t.v != "pool_acquire_timeout" && x.v == "0")
            })
        {
            skip = 3;
        }
        if skip > 0 {
            skip -= 1;
            continue;
        }
        let raw = if !quoted
            && t.v == "client_timeout"
            && tokens.get(i + 1).is_some_and(|x| x.v == ":")
        {
            "offline_latency"
        } else {
            &src[t.pos..end]
        };
        if raw == "}" {
            depth = depth.checked_sub(1).ok_or("E000 unmatched closing brace")?;
            newline(&mut output)
        }
        if output.is_empty() || output.ends_with('\n') {
            output.push_str(&"  ".repeat(depth))
        } else if !matches!(raw, ":" | ".." | "]") && !matches!(previous, ".." | "[") {
            output.push(' ')
        }
        output.push_str(raw);
        if raw == "{" {
            depth += 1;
            if depth > 64 {
                return Err("E013 nesting exceeds 64".into());
            }
        }
        if matches!(raw, "{" | "}") {
            newline(&mut output)
        }
        if output.len() > INPUT_LIMIT {
            return Err("E013 formatted document exceeds limit".into());
        }
        previous = raw;
    }
    if depth != 0 {
        return Err("E000 missing closing brace".into());
    }
    newline(&mut output);
    if output.is_empty() {
        output.push('\n')
    }
    Ok(output)
}

/// Word tokens with byte offsets for editor features. Comments are skipped.
pub fn words(text: &str) -> R<Vec<(usize, &str)>> {
    Ok(Parser::new(("source", text))?
        .tokens
        .into_iter()
        .filter(|t| !t.v.is_empty())
        .map(|t| (t.pos, t.v))
        .collect())
}
