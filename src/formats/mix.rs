//! Elixir `mix.lock`: a map literal of Elixir terms, read with a small term parser.

use crate::model::{Package, Source, line_of};

pub fn parse(text: &str) -> Result<Vec<Package>, String> {
    let mut p = Parser {
        s: text.as_bytes(),
        i: 0,
    };
    let Term::Map(entries) = p.term()? else {
        return Err("expected a map literal".into());
    };
    let mut out = Vec::new();
    for (key, value) in entries {
        let Term::Str(name) = key else { continue };
        let Term::Tuple(items) = value else { continue };
        let line = line_of(text, &format!("\"{name}\":"));
        if let Some(pkg) = to_package(&name, &items, line) {
            out.push(pkg);
        }
    }
    Ok(out)
}

fn to_package(name: &str, items: &[Term], line: usize) -> Option<Package> {
    let str_at = |i: usize| match items.get(i) {
        Some(Term::Str(s)) => Some(s.as_str()),
        _ => None,
    };
    let kind = match items.first() {
        Some(Term::Atom(a)) => a.as_str(),
        _ => return None,
    };
    let mut pkg = match kind {
        // {:hex, :name, version, inner_checksum, managers, deps, repo, outer_checksum}
        "hex" => {
            let repo = str_at(6).unwrap_or("hexpm");
            let url =
                (repo != "hexpm" && !repo.starts_with("hexpm:")).then(|| format!("hex+{repo}"));
            let mut pkg = Package::new(
                name,
                str_at(2).map(str::to_string),
                Source::Registry { url },
            );
            pkg.integrity_expected = true;
            pkg.has_integrity = [3, 7]
                .iter()
                .any(|&i| str_at(i).is_some_and(|h| !h.is_empty()));
            pkg
        }
        // {:git, url, revision, opts}
        "git" => Package::new(
            name,
            None,
            Source::Git {
                url: str_at(1).unwrap_or_default().to_string(),
                commit: str_at(2).map(str::to_string),
            },
        ),
        _ => Package::new(name, None, Source::Local),
    };
    pkg.line = line;
    Some(pkg)
}

#[derive(Debug, Clone, PartialEq)]
enum Term {
    Map(Vec<(Term, Term)>),
    Tuple(Vec<Term>),
    List(Vec<Term>),
    Str(String),
    Atom(String),
    Other,
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while let Some(&c) = self.s.get(self.i) {
            if c.is_ascii_whitespace() {
                self.i += 1;
            } else if c == b'#' {
                while self.s.get(self.i).is_some_and(|&c| c != b'\n') {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.s.get(self.i).copied()
    }

    fn expect(&mut self, c: u8) -> Result<(), String> {
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            Err(format!("expected '{}' at byte {}", c as char, self.i))
        }
    }

    fn term(&mut self) -> Result<Term, String> {
        match self.peek() {
            Some(b'%') => {
                self.i += 1;
                self.expect(b'{')?;
                let mut entries = Vec::new();
                while self.peek() != Some(b'}') {
                    let key = self.key_or_term()?;
                    let value = match key {
                        KeyOr::Key(k) => (Term::Atom(k), self.term()?),
                        KeyOr::Term(t) => {
                            self.expect(b'=')?;
                            self.expect(b'>')?;
                            (t, self.term()?)
                        }
                        KeyOr::StrKey(k) => (Term::Str(k), self.term()?),
                    };
                    entries.push(value);
                    if self.peek() == Some(b',') {
                        self.i += 1;
                    }
                }
                self.i += 1;
                Ok(Term::Map(entries))
            }
            Some(b'{') => {
                self.i += 1;
                Ok(Term::Tuple(self.seq(b'}')?))
            }
            Some(b'[') => {
                self.i += 1;
                Ok(Term::List(self.seq(b']')?))
            }
            Some(b'"') => Ok(Term::Str(self.string()?)),
            Some(b':') => {
                self.i += 1;
                if self.peek() == Some(b'"') {
                    return Ok(Term::Atom(self.string()?));
                }
                Ok(Term::Atom(self.word()))
            }
            Some(_) => {
                let w = self.word();
                if w.is_empty() {
                    return Err(format!("unexpected character at byte {}", self.i));
                }
                Ok(Term::Other)
            }
            None => Err("unexpected end of input".into()),
        }
    }

    /// A sequence of terms up to `close`; keyword pairs (`key: value`) become 2-tuples.
    fn seq(&mut self, close: u8) -> Result<Vec<Term>, String> {
        let mut items = Vec::new();
        while self.peek() != Some(close) {
            let item = match self.key_or_term()? {
                KeyOr::Key(k) => Term::Tuple(vec![Term::Atom(k), self.term()?]),
                KeyOr::StrKey(k) => Term::Tuple(vec![Term::Atom(k), self.term()?]),
                KeyOr::Term(t) => t,
            };
            items.push(item);
            if self.peek() == Some(b',') {
                self.i += 1;
            } else if self.peek() != Some(close) {
                return Err(format!("expected ',' at byte {}", self.i));
            }
        }
        self.i += 1;
        Ok(items)
    }

    fn key_or_term(&mut self) -> Result<KeyOr, String> {
        let start = self.i;
        match self.peek() {
            Some(b'"') => {
                let s = self.string()?;
                if self.s.get(self.i) == Some(&b':')
                    && self.s.get(self.i + 1).is_some_and(u8::is_ascii_whitespace)
                {
                    self.i += 1;
                    return Ok(KeyOr::StrKey(s));
                }
                Ok(KeyOr::Term(Term::Str(s)))
            }
            Some(c) if c.is_ascii_alphabetic() || c == b'_' => {
                let w = self.word();
                if self.s.get(self.i) == Some(&b':') {
                    self.i += 1;
                    return Ok(KeyOr::Key(w));
                }
                self.i = start;
                Ok(KeyOr::Term(self.term()?))
            }
            _ => Ok(KeyOr::Term(self.term()?)),
        }
    }

    fn word(&mut self) -> String {
        let start = self.i;
        while self.s.get(self.i).is_some_and(|&c| {
            c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'?' | b'!' | b'@' | b'-')
        }) {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.s[start..self.i]).into_owned()
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = Vec::new();
        loop {
            match self.s.get(self.i) {
                None => return Err("unterminated string".into()),
                Some(b'"') => {
                    self.i += 1;
                    return Ok(String::from_utf8_lossy(&out).into_owned());
                }
                Some(b'\\') => {
                    if let Some(&c) = self.s.get(self.i + 1) {
                        out.push(c);
                    }
                    self.i += 2;
                }
                Some(&c) => {
                    out.push(c);
                    self.i += 1;
                }
            }
        }
    }
}

enum KeyOr {
    Key(String),
    StrKey(String),
    Term(Term),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_terms() {
        let mut p = Parser {
            s: br#"%{"a": {:hex, :a, "1.0.0", "ab", [:mix], [{:b, "~> 1.0", [hex: :b, repo: "hexpm", optional: true]}], "hexpm", "cd"}}"#,
            i: 0,
        };
        let Term::Map(m) = p.term().unwrap() else {
            panic!("not a map")
        };
        assert_eq!(m.len(), 1);
        let Term::Tuple(items) = &m[0].1 else {
            panic!("not a tuple")
        };
        assert_eq!(items.len(), 8);
        assert_eq!(items[7], Term::Str("cd".into()));
    }
}
