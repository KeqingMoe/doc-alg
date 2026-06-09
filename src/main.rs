#![allow(unused)]

use std::fmt::{self, Display, Write};

#[derive(Debug, Clone)]
enum Doc {
  Nil,
  Text(String),
  // 断行点：
  // - flat 模式下输出 `flat`
  // - broken 模式下输出 `broken`，然后换行并缩进
  Break { flat: String, broken: String },
  Concat(Vec<Doc>),
  Nest(usize, Box<Doc>),
  Union(Box<Doc>, Box<Doc>),
}

fn nil() -> Doc {
  Doc::Nil
}

fn text(s: impl Into<String>) -> Doc {
  Doc::Text(s.into())
}

fn concat(docs: impl IntoIterator<Item = Doc>) -> Doc {
  let mut out = Vec::new();

  for doc in docs {
    match doc {
      Doc::Nil => {}
      Doc::Concat(docs) => out.extend(docs),
      doc => out.push(doc),
    }
  }

  match out.len() {
    0 => Doc::Nil,
    1 => out.pop().unwrap(),
    _ => Doc::Concat(out),
  }
}

fn break_with(flat: impl Into<String>, broken: impl Into<String>) -> Doc {
  Doc::Break {
    flat: flat.into(),
    broken: broken.into(),
  }
}

// Wadler 的 `line`：
// - flat 时变成一个空格
// - broken 时真正换行
fn line() -> Doc {
  break_with(" ", "")
}

impl Doc {
  fn flatten(&self) -> Doc {
    match self {
      Doc::Nil => nil(),
      Doc::Text(s) => text(s.clone()),
      Doc::Break { flat, .. } => text(flat.clone()),
      Doc::Concat(docs) => concat(docs.iter().map(Doc::flatten)),
      Doc::Nest(_, doc) => doc.flatten(),
      Doc::Union(flat, _) => flat.flatten(),
    }
  }

  fn append(self, other: Doc) -> Doc {
    concat([self, other])
  }

  fn nest(self, indent: usize) -> Doc {
    Doc::Nest(indent, Box::new(self))
  }

  fn group(self) -> Doc {
    Doc::Union(Box::new(self.flatten()), Box::new(self))
  }
}

fn render(out: &mut impl Write, width: usize, doc: &Doc) -> Result<(), fmt::Error> {
  let mut col = 0;
  let mut stack = vec![(0usize, doc)];

  while let Some((indent, doc)) = stack.pop() {
    match doc {
      Doc::Nil => {}
      Doc::Text(s) => {
        write!(out, "{s}")?;
        col += display_width(s);
      }
      Doc::Break { broken, .. } => {
        writeln!(out, "{broken}")?;
        for _ in 0..indent {
          out.write_char(' ')?;
        }
        col = indent;
      }
      Doc::Concat(docs) => {
        stack.extend(docs.iter().rev().map(|doc| (indent, doc)));
      }
      Doc::Nest(extra, doc) => {
        stack.push((indent + extra, doc));
      }
      Doc::Union(flat, broken) => {
        let fit = width
          .checked_sub(col)
          .map(|remaining| fits(remaining, flat))
          .unwrap_or(false);

        stack.push((indent, if fit { flat } else { broken }));
      }
    }
  }

  Ok(())
}

// Wadler 风格的 fits：
// 只检查“当前这一行”还能不能放下。
fn fits(mut remaining: usize, doc: &Doc) -> bool {
  let mut stack = vec![doc];

  while let Some(doc) = stack.pop() {
    match doc {
      Doc::Nil => {}
      Doc::Text(s) => match remaining.checked_sub(display_width(s)) {
        Some(new) => remaining = new,
        None => return false,
      },
      Doc::Break { .. } => return true,
      Doc::Concat(docs) => {
        for doc in docs.iter().rev() {
          stack.push(doc);
        }
      }
      Doc::Nest(_, doc) => {
        stack.push(doc);
      }
      Doc::Union(flat, _) => {
        stack.push(flat);
      }
    }
  }

  true
}

fn display_width(s: &str) -> usize {
  // 这里只假设输入全是 ASCII。
  // 真要做严谨的显示宽度，请用 unicode-width 之类的库。
  s.len()
}

impl Display for Doc {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let width = f.width().unwrap_or(80);
    render(f, width, self)
  }
}

fn join(docs: impl IntoIterator<Item = Doc>, sep: Doc) -> Doc {
  let mut iter = docs.into_iter();
  let Some(mut r) = iter.next() else {
    return nil();
  };

  for doc in iter {
    r = r.append(sep.clone()).append(doc)
  }

  r
}

// 这个断行点用于尾逗号：
// - flat 时负责右括号前的那个空格
// - broken 时输出 `,`，然后换行
fn tail_comma() -> Doc {
  break_with(" ", ",")
}

fn kv(k: impl ToString, v: Doc) -> Doc {
  concat([str(k), text(": "), v]).group()
}

fn delim(
  left: impl Into<String>,
  items: impl IntoIterator<Item = Doc>,
  right: impl Into<String>,
) -> Doc {
  let left = text(left.into());
  let right = text(right.into());

  let items: Vec<_> = items.into_iter().collect();
  if items.is_empty() {
    return concat([left, right]);
  }

  let body = join(items, concat([text(","), line()]));

  concat([left, concat([line(), body]).nest(4), tail_comma(), right]).group()
}

fn arr(items: impl IntoIterator<Item = Doc>) -> Doc {
  delim("[", items, "]")
}

fn obj(items: impl IntoIterator<Item = Doc>) -> Doc {
  delim("{", items, "}")
}

fn str(x: impl ToString) -> Doc {
  text(format!("{:?}", x.to_string()))
}

fn main() {
  let doc = obj([
    kv("name", str("komorebi-workspace")),
    kv("private", text("true")),
    kv("type", str("module")),
    kv("workspace", arr([str("packages/*"), str("examples/*")])),
    kv(
      "script",
      obj([
        kv("run", str("npm --workspace examples/basic run dev")),
        kv("test", str("vitest run")),
        kv("docs:dev", str("vitepress dev docs")),
      ]),
    ),
    kv("engine", obj([kv("node", str(">=22.12.0"))])),
  ]);

  println!("width 40:");
  println!("{doc:40}");
  println!();

  println!("width 200:");
  println!("{doc:200}");
  println!();

  println!("width 400:");
  println!("{doc:400}");
}
