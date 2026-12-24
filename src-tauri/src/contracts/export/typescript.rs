//! ts-rs가 만든 한 줄짜리 타입을 사람이 읽을 수 있게 고쳐 쓴다.

const MAX_LINE: usize = 140;

/// 괄호 밖에 있는 글자로 나눈다. 글자열과 주석 안은 세지 않는다.
fn split_top(text: &str, separator: char) -> Vec<String> {
    let mut parts = vec![String::new()];
    let (mut depth, mut quoted, mut comment) = (0_i32, false, false);
    let mut previous = ' ';
    for letter in text.chars() {
        match letter {
            '*' if previous == '/' && !quoted => comment = true,
            '/' if previous == '*' && comment => comment = false,
            '"' if !comment => quoted = !quoted,
            '{' | '[' | '(' | '<' if !quoted && !comment => depth += 1,
            '}' | ']' | ')' | '>' if !quoted && !comment => depth -= 1,
            _ => {}
        }
        previous = letter;
        if letter == separator && depth == 0 && !quoted && !comment {
            parts.push(String::new());
        } else if let Some(last) = parts.last_mut() {
            last.push(letter);
        }
    }
    parts.into_iter().map(|part| part.trim().to_owned()).filter(|part| !part.is_empty()).collect()
}

/// `/** ... */`의 줄. 앞뒤의 기호를 뗀다.
pub fn doc_lines(comment: &str) -> Vec<String> {
    comment
        .lines()
        .map(|line| line.trim().trim_start_matches("/**").trim_end_matches("*/"))
        .map(|line| line.trim_start().strip_prefix('*').unwrap_or(line))
        .map(|line| line.strip_prefix(' ').unwrap_or(line).trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches('\n')
        .lines()
        .map(str::to_owned)
        .collect()
}

pub fn doc_comment(lines: &[String], indent: &str) -> String {
    match lines {
        [] => String::new(),
        [only] => format!("{indent}/** {only} */\n"),
        many => {
            let body: String = many.iter().map(|line| format!("{indent} * {line}").trim_end().to_owned() + "\n").collect();
            format!("{indent}/**\n{body}{indent} */\n")
        }
    }
}

struct Field {
    docs: Vec<String>,
    name: String,
    ty: String,
}

fn field(text: &str, indent: &str) -> Field {
    let (docs, rest) = match text.rfind("*/") {
        Some(end) if text.starts_with("/**") => (doc_lines(&text[..end + 2]), text[end + 2..].trim()),
        _ => (vec![], text),
    };
    let parts = split_top(rest, ':');
    let name = parts.first().map(|name| name.replace('"', "")).unwrap_or_default();
    Field { docs, name, ty: pretty(&parts[1..].join(": "), indent) }
}

fn record(name: &str, ty: &str, indent: &str) -> Option<String> {
    let key = name.strip_prefix("[key in ")?;
    let value = pretty(ty, indent);
    Some(match key.strip_suffix("]?") {
        Some(key) => format!("Partial<Record<{key}, {value}>>"),
        None => format!("Record<{}, {value}>", key.trim_end_matches(']')),
    })
}

fn object(inner: &str, indent: &str) -> String {
    let deeper = format!("{indent}  ");
    let fields: Vec<Field> = split_top(inner, ',').iter().map(|part| field(part, &deeper)).collect();
    if let [only] = fields.as_slice()
        && let Some(text) = record(&only.name, &only.ty, indent)
    {
        return text;
    }
    let short = fields.iter().map(|f| format!("{}: {}", f.name, f.ty)).collect::<Vec<_>>().join("; ");
    if fields.iter().all(|f| f.docs.is_empty()) && !short.contains('\n') && short.len() + indent.len() < MAX_LINE / 2 {
        return format!("{{ {short} }}");
    }
    let lines: String = fields.iter().map(|f| format!("{}{deeper}{}: {};\n", doc_comment(&f.docs, &deeper), f.name, f.ty)).collect();
    format!("{{\n{lines}{indent}}}")
}

/// 타입 하나를 보기 좋게 쓴다.
pub fn pretty(text: &str, indent: &str) -> String {
    let text = text.trim();
    let choices = split_top(text, '|');
    if choices.len() > 1 {
        let parts: Vec<String> = choices.iter().map(|part| pretty(part, indent)).collect();
        let line = parts.join(" | ");
        if line.chars().count() < MAX_LINE && !line.contains('\n') {
            return line;
        }
        return parts.iter().map(|part| format!("\n{indent}  | {}", part.replace('\n', "\n  "))).collect();
    }
    if let Some(inner) = text.strip_prefix("Array<").and_then(|rest| rest.strip_suffix('>')) {
        let item = pretty(inner, indent);
        return if item.contains([' ', '|']) { format!("({item})[]") } else { format!("{item}[]") };
    }
    match text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
        Some(inner) => object(inner, indent),
        None => text.to_owned(),
    }
}

/// `type 이름 = 모양;`을 내보내는 선언으로 바꾼다. 글자만 고르는 타입에 list를 주면 그 이름의 배열도 만든다.
pub fn declaration(decl: &str, docs: Option<&str>, list: Option<&str>) -> String {
    let (name, body) = decl.trim_start_matches("type ").trim_end_matches(';').split_once(" = ").unwrap_or_default();
    let docs = doc_comment(&docs.map(doc_lines).unwrap_or_default(), "");
    if let Some(list) = list {
        let values = wrap(&split_top(body, '|'));
        return format!("{docs}export const {list} = [{values}] as const;\nexport type {name} = (typeof {list})[number];\n");
    }
    let body = pretty(body, "");
    if body.starts_with("{\n") {
        return format!("{docs}export interface {name} {body}\n");
    }
    format!("{docs}export type {name} ={}{body};\n", if body.starts_with('\n') { "" } else { " " })
}

fn wrap(values: &[String]) -> String {
    let line = values.join(", ");
    if line.len() < MAX_LINE - 40 {
        return line;
    }
    let rows: String = values.chunks(6).map(|row| format!("\n  {},", row.join(", "))).collect();
    format!("{rows}\n")
}

/// 주석과 글자열을 뺀 글에서 이 이름을 쓰는가
pub fn mentions(text: &str, name: &str) -> bool {
    let code = strip_comments(text);
    code.split(|letter: char| !letter.is_alphanumeric() && letter != '_').any(|word| word == name)
}

fn strip_comments(text: &str) -> String {
    text.split("/*").enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once("*/").map_or("", |(_, rest)| rest) }).collect()
}

#[cfg(test)]
mod tests {
    use super::{declaration, mentions};

    #[test]
    fn writes_objects_records_and_lists() {
        let decl =
            "type A = { /**\n * 설명, 쉼표: 있음\n */\nkey: string, map?: { [key in string]: B }, few: { [key in K]?: B }, list: Array<number | null>, };";
        assert_eq!(
            declaration(decl, None, None),
            "export interface A {\n  /** 설명, 쉼표: 있음 */\n  key: string;\n  map?: Record<string, B>;\n  few: Partial<Record<K, B>>;\n  list: (number | null)[];\n}\n"
        );
    }

    #[test]
    fn writes_a_value_list_next_to_the_type() {
        assert_eq!(
            declaration(r#"type A = "x" | "y";"#, None, Some("AS")),
            "export const AS = [\"x\", \"y\"] as const;\nexport type A = (typeof AS)[number];\n"
        );
    }

    #[test]
    fn ignores_names_in_comments() {
        assert!(!mentions("/** Finding.id */ a: string", "Finding"));
        assert!(mentions("a: Finding[]", "Finding"));
    }
}
