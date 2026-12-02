//! Parsed api/dockplus.api.toml: types, methods (commands + queries) and events, in file order.

pub struct Field {
    pub name: String,
    pub ty: String,
}

pub struct TypeDef {
    pub name: String,
    pub fields: Vec<Field>,
}

pub struct Method {
    pub name: String,
    pub doc: Option<String>,
    pub args: Vec<Field>,
    pub returns: String,
}

pub enum Payload {
    Named(String),
    Inline(Vec<Field>),
}

pub struct EventDef {
    pub topic: String,
    pub doc: Option<String>,
    pub payload: Payload,
}

pub struct Api {
    pub version: u32,
    pub types: Vec<TypeDef>,
    pub methods: Vec<Method>,
    pub events: Vec<EventDef>,
}

fn fields(v: &toml::Value) -> Vec<Field> {
    v.as_table()
        .map(|t| {
            t.iter()
                .map(|(k, v)| Field {
                    name: k.clone(),
                    ty: v.as_str().expect("field type").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn doc(v: &toml::Value) -> Option<String> {
    v.get("doc").and_then(|d| d.as_str()).map(str::to_string)
}

pub fn parse(src: &str) -> Api {
    let root: toml::Value = toml::from_str(src).expect("api toml");
    let section = |k: &str| {
        root.get(k)
            .and_then(|v| v.as_table())
            .cloned()
            .unwrap_or_default()
    };
    let types = section("type")
        .iter()
        .map(|(n, v)| TypeDef {
            name: n.clone(),
            fields: fields(v),
        })
        .collect();
    let mut methods = vec![];
    for kind in ["command", "query"] {
        for (n, v) in section(kind).iter() {
            methods.push(Method {
                name: n.clone(),
                doc: doc(v),
                args: fields(&v["args"]),
                returns: v["returns"].as_str().expect("returns").to_string(),
            });
        }
    }
    let events = section("event")
        .iter()
        .map(|(n, v)| EventDef {
            topic: n.clone(),
            doc: doc(v),
            payload: match &v["payload"] {
                toml::Value::String(s) => Payload::Named(s.clone()),
                other => Payload::Inline(fields(other)),
            },
        })
        .collect();
    Api {
        version: root["version"].as_integer().expect("version") as u32,
        types,
        methods,
        events,
    }
}

/// "timer.start" -> "timerStart"; "duration_ms" -> "durationMs".
pub fn camel(s: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for c in s.chars() {
        if c == '.' || c == '_' {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// "timer.removed" -> "TimerRemoved".
pub fn pascal(s: &str) -> String {
    let c = camel(s);
    let mut ch = c.chars();
    ch.next()
        .map(|f| f.to_uppercase().collect::<String>() + ch.as_str())
        .unwrap_or_default()
}
