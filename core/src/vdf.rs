//! Valve's text KeyValues format ("VDF"), as Steam writes `localconfig.vdf`,
//! `libraryfolders.vdf` and `appmanifest_*.acf`. Order is kept so a file Kwezt rewrites only
//! changes where Kwezt changed it.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Obj(Vec<(String, Value)>),
}

impl Value {
    /// The child named `key` (Steam is not consistent about case, so this ignores it).
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(v) => v.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            Value::Str(_) => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        match self {
            Value::Obj(v) => v.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            Value::Str(_) => None,
        }
    }

    /// The child object named `key`, created empty when missing.
    pub fn obj_mut(&mut self, key: &str) -> Option<&mut Value> {
        if self.get(key).is_none() {
            if let Value::Obj(v) = self {
                v.push((key.to_string(), Value::Obj(Vec::new())));
            }
        }
        self.get_mut(key).filter(|v| matches!(v, Value::Obj(_)))
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            Value::Obj(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Obj(v) => v,
            Value::Str(_) => &[],
        }
    }

    /// Sets (or with `None` removes) a string child.
    pub fn set_str(&mut self, key: &str, value: Option<&str>) {
        let Value::Obj(v) = self else { return };
        let at = v.iter().position(|(k, _)| k.eq_ignore_ascii_case(key));
        match (at, value) {
            (Some(i), Some(s)) => v[i].1 = Value::Str(s.to_string()),
            (Some(i), None) => {
                v.remove(i);
            }
            (None, Some(s)) => v.push((key.to_string(), Value::Str(s.to_string()))),
            (None, None) => {}
        }
    }
}

/// Parses a whole file: one or more top-level `"key" { ... }` pairs, returned as an object.
pub fn parse(text: &str) -> Result<Value, String> {
    let mut p = Parser { c: text.chars().collect(), i: 0 };
    let items = p.items(true)?;
    Ok(Value::Obj(items))
}

struct Parser {
    c: Vec<char>,
    i: usize,
}

impl Parser {
    fn skip(&mut self) {
        loop {
            while self.i < self.c.len() && self.c[self.i].is_whitespace() {
                self.i += 1;
            }
            if self.i + 1 < self.c.len() && self.c[self.i] == '/' && self.c[self.i + 1] == '/' {
                while self.i < self.c.len() && self.c[self.i] != '\n' {
                    self.i += 1;
                }
            } else {
                return;
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.skip();
        if self.c.get(self.i) != Some(&'"') {
            // Unquoted token (rare, but allowed).
            let start = self.i;
            while self.i < self.c.len() && !self.c[self.i].is_whitespace() && !matches!(self.c[self.i], '{' | '}' | '"') {
                self.i += 1;
            }
            if start == self.i {
                return Err(format!("expected a string at character {}", self.i));
            }
            return Ok(self.c[start..self.i].iter().collect());
        }
        self.i += 1;
        let mut s = String::new();
        while let Some(&ch) = self.c.get(self.i) {
            self.i += 1;
            match ch {
                '"' => return Ok(s),
                '\\' => {
                    let e = *self.c.get(self.i).ok_or("file ends inside a string")?;
                    self.i += 1;
                    s.push(match e {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                }
                _ => s.push(ch),
            }
        }
        Err("file ends inside a string".into())
    }

    fn items(&mut self, top: bool) -> Result<Vec<(String, Value)>, String> {
        let mut out = Vec::new();
        loop {
            self.skip();
            match self.c.get(self.i) {
                None if top => return Ok(out),
                None => return Err("missing }".into()),
                Some('}') if !top => {
                    self.i += 1;
                    return Ok(out);
                }
                Some('}') => return Err(format!("unexpected }} at character {}", self.i)),
                _ => {}
            }
            let key = self.string()?;
            self.skip();
            if self.c.get(self.i) == Some(&'{') {
                self.i += 1;
                out.push((key, Value::Obj(self.items(false)?)));
            } else {
                out.push((key, Value::Str(self.string()?)));
            }
        }
    }
}

fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Writes the format back the way Steam does (tabs, braces on their own lines).
pub fn to_string(root: &Value) -> String {
    let mut out = String::new();
    write_items(root.entries(), 0, &mut out);
    out
}

fn write_items(items: &[(String, Value)], depth: usize, out: &mut String) {
    let pad = "\t".repeat(depth);
    for (k, v) in items {
        match v {
            Value::Str(s) => out.push_str(&format!("{pad}{}\t\t{}\n", quote(k), quote(s))),
            Value::Obj(children) => {
                out.push_str(&format!("{pad}{}\n{pad}{{\n", quote(k)));
                write_items(children, depth + 1, out);
                out.push_str(&format!("{pad}}}\n"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"620\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"PROTON_LOG=1 %command% -novid \\\"x\\\"\"\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1700000000\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";

    #[test]
    fn round_trip_and_edit() {
        let mut v = parse(SAMPLE).unwrap();
        assert_eq!(to_string(&v), SAMPLE, "unchanged file is written back byte for byte");
        let app = v.get_mut("UserLocalConfigStore").unwrap().get_mut("software").unwrap().get_mut("valve").unwrap().get_mut("steam").unwrap().get_mut("Apps").unwrap().get_mut("620").unwrap();
        assert_eq!(app.get("LaunchOptions").unwrap().str(), Some("PROTON_LOG=1 %command% -novid \"x\""));
        app.set_str("LaunchOptions", None);
        assert!(app.get("LaunchOptions").is_none());
        let again = parse(&to_string(&v)).unwrap();
        assert_eq!(again, v);
    }

    #[test]
    fn comments_unquoted_and_errors() {
        let v = parse("// header\n\"a\" { key value \"b\" \"c:\\\\path\" }").unwrap();
        assert_eq!(v.get("a").unwrap().get("key").unwrap().str(), Some("value"));
        assert_eq!(v.get("a").unwrap().get("b").unwrap().str(), Some("c:\\path"));
        assert!(parse("\"a\" { \"b\" \"c\"").is_err());
        assert!(parse("\"a\" \"unterminated").is_err());
    }
}
