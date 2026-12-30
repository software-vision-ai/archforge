use archforge_engine::{CommandError, DefaultKind, Reason, WholeLimit};
use archforge_mof::{ClassId, Obj, PropId, Store, Value as MofValue};

use crate::commands::{fail, name_of, refuse, short};
use crate::reads::Reads;
use crate::{
    DURATION, DURATION_INTERVAL, ENUMERATION, ENUMERATION_LITERAL, EXPRESSION, INSTANCE_VALUE, INTERVAL, LITERAL_BOOLEAN, LITERAL_INTEGER,
    LITERAL_NULL, LITERAL_REAL, LITERAL_STRING, LITERAL_UNLIMITED_NATURAL, OPAQUE_EXPRESSION, STRING_EXPRESSION, TIME_EXPRESSION, TIME_INTERVAL,
    duration, duration_interval, expression, instance_value, interval, literal_boolean, literal_integer, literal_real, literal_string,
    literal_unlimited_natural, opaque_expression, string_expression, time_expression, time_interval, typed_element,
};

pub const MAX_TEXT: usize = 1000;
const LISTED: usize = 12;
const MAX_DEPTH: usize = 8;

fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueForm {
    Integer,
    Real,
    Boolean,
    UnlimitedNatural,
    String,
    Enumeration(Obj),
    Opaque,
}

impl ValueForm {
    pub fn built_in(name: &str) -> Option<ValueForm> {
        Some(match name {
            "Integer" => ValueForm::Integer,
            "Real" => ValueForm::Real,
            "Boolean" => ValueForm::Boolean,
            "UnlimitedNatural" => ValueForm::UnlimitedNatural,
            "String" => ValueForm::String,
            _ => return None,
        })
    }

    pub fn of(store: &Store, ty: Option<Obj>) -> ValueForm {
        match ty {
            Some(t) if crate::members::is_built_in(store, t) => ValueForm::built_in(&name_of(store, t)).unwrap_or(ValueForm::Opaque),
            Some(t) if store.class_of(t).ok() == Some(ENUMERATION) => ValueForm::Enumeration(t),
            _ => ValueForm::Opaque,
        }
    }

    pub fn accepted(self, store: &Store) -> String {
        match self {
            ValueForm::Integer => "an Integer's default is a whole number, such as 42 or -7".into(),
            ValueForm::Real => "a Real's default is a number, such as 2.5 or -1e3".into(),
            ValueForm::Boolean => "a Boolean's default is true or false".into(),
            ValueForm::UnlimitedNatural => "an UnlimitedNatural's default is a whole number of 0 or more, or *".into(),
            ValueForm::String => "a String's default is any text".into(),
            ValueForm::Opaque => "this type's default is any text".into(),
            ValueForm::Enumeration(e) => {
                let names: Vec<String> = crate::commands::literals(store, e).into_iter().map(|l| name_of(store, l)).collect();
                if names.is_empty() {
                    return format!("the enumeration {} has no literals yet, so it takes no default", name_of(store, e));
                }
                let more = names.len().saturating_sub(LISTED);
                let shown = names.into_iter().take(LISTED).collect::<Vec<_>>().join(", ");
                let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
                format!("a default of the enumeration {} is one of its literals: {shown}{tail}", name_of(store, e))
            }
        }
    }
}

pub fn form_of(store: &Store, feature: Obj) -> ValueForm {
    ValueForm::of(store, one(store, feature, typed_element::TYPE))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Integer(i64),
    Real(f64),
    Boolean(bool),
    Unlimited(Option<u64>),
    String(String),
    Literal(Obj),
    Instance(Obj),
    Opaque(String),
    Null,
    Data(Box<crate::data_values::DataValue>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    TooLong,
    Malformed(String, ValueForm),
    PastLimit(String, WholeLimit),
}

pub(crate) fn past(limit: WholeLimit) -> String {
    match limit {
        WholeLimit::IntegerMax { max } => format!("larger than the largest Integer, {max}"),
        WholeLimit::IntegerMin { min } => format!("smaller than the smallest Integer, {min}"),
        WholeLimit::UnlimitedNaturalMax { max } => format!("larger than the largest UnlimitedNatural, {max}; * stands for no limit"),
    }
}

impl ValueError {
    pub fn said(&self, store: &Store) -> String {
        match self {
            ValueError::TooLong => format!("the default value is longer than {MAX_TEXT} characters; a default is at most {MAX_TEXT}"),
            ValueError::Malformed(value, form) => format!("the default value {value:?} does not read: {}", form.accepted(store)),
            ValueError::PastLimit(value, limit) => format!("the default value {value:?} is {}", past(*limit)),
        }
    }

    pub fn reason(&self, store: &Store) -> Reason {
        let kind = |form: ValueForm| match form {
            ValueForm::Integer => DefaultKind::Integer,
            ValueForm::Real => DefaultKind::Real,
            ValueForm::Boolean => DefaultKind::Boolean,
            ValueForm::UnlimitedNatural => DefaultKind::UnlimitedNatural,
            ValueForm::Enumeration(e) => DefaultKind::Literal(name_of(store, e).into()),
            ValueForm::String | ValueForm::Opaque => DefaultKind::Text,
        };
        match self {
            ValueError::TooLong => Reason::DefaultTooLong { max: MAX_TEXT },
            ValueError::Malformed(value, form) => Reason::DefaultUnread { value: value.as_str().into(), kind: kind(*form) },
            ValueError::PastLimit(value, limit) => Reason::DefaultPastLimit { value: value.as_str().into(), limit: *limit },
        }
    }

    pub fn refusal(&self, store: &Store) -> CommandError {
        refuse("default", self.said(store)).because(self.reason(store))
    }
}

fn whole(s: &str) -> bool {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

pub fn parse(store: &Store, form: ValueForm, text: &str) -> Result<Option<Value>, ValueError> {
    read(store, form, text, true)
}

pub fn reread(store: &Store, form: ValueForm, v: Obj) -> Result<Option<Value>, ValueError> {
    if stored(store, v) == Some(Value::Null) {
        return Ok(Some(Value::Null));
    }
    let kept = if store.class_of(v).ok() == Some(LITERAL_STRING) {
        store.get(v, literal_string::VALUE).ok().and_then(|s| s.as_str().map(str::to_string)).unwrap_or_default()
    } else {
        text(store, v)
    };
    read(store, form, &kept, false)
}

fn read(store: &Store, form: ValueForm, text: &str, escaped: bool) -> Result<Option<Value>, ValueError> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let text = match form {
        ValueForm::String if escaped => std::borrow::Cow::Owned(text.replace("\\\"", "\"")),
        _ => std::borrow::Cow::Borrowed(text),
    };
    if text.chars().count() > MAX_TEXT {
        return Err(ValueError::TooLong);
    }
    let bad = || ValueError::Malformed(short(t), form);
    let past = |limit| ValueError::PastLimit(short(t), limit);
    Ok(Some(match form {
        ValueForm::Integer if whole(t) => {
            let limit = if t.starts_with('-') { WholeLimit::IntegerMin { min: i64::MIN } } else { WholeLimit::IntegerMax { max: i64::MAX } };
            Value::Integer(t.parse::<i64>().map_err(|_| past(limit))?)
        }
        ValueForm::Integer => return Err(bad()),
        ValueForm::Real => {
            let plain = t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'));
            let n = if plain && t.bytes().any(|b| b.is_ascii_digit()) { t.parse::<f64>().map_err(|_| bad())? } else { return Err(bad()) };
            if !n.is_finite() {
                return Err(bad());
            }
            Value::Real(n)
        }
        ValueForm::Boolean => match t.to_ascii_lowercase().as_str() {
            "true" => Value::Boolean(true),
            "false" => Value::Boolean(false),
            _ => return Err(bad()),
        },
        ValueForm::UnlimitedNatural => {
            if t == "*" {
                Value::Unlimited(None)
            } else if t.bytes().all(|b| b.is_ascii_digit()) {
                let n = t.parse::<i64>().ok().and_then(|n| u64::try_from(n).ok());
                Value::Unlimited(Some(n.ok_or_else(|| past(WholeLimit::UnlimitedNaturalMax { max: i64::MAX }))?))
            } else {
                return Err(bad());
            }
        }
        ValueForm::String => Value::String(text.into_owned()),
        ValueForm::Opaque => Value::Opaque(text.to_string()),
        ValueForm::Enumeration(e) => {
            let l = crate::commands::literals(store, e).into_iter().find(|l| archforge_mof::same_name(&name_of(store, *l), t)).ok_or_else(bad)?;
            Value::Literal(l)
        }
    }))
}

pub fn text(store: &Store, v: Obj) -> String {
    text_within(store, v, usize::MAX)
}

fn start_of(s: &str, chars: usize) -> String {
    if chars == usize::MAX { s.to_string() } else { s.chars().take(chars).collect() }
}

pub fn text_within<S: crate::reads::Reads + ?Sized>(store: &S, v: Obj, chars: usize) -> String {
    let get = |prop| store.get(v, prop).ok();
    let held = |s: &str| start_of(s, chars);
    match store.class_of(v).ok() {
        Some(c) if c == LITERAL_INTEGER => match get(literal_integer::VALUE) {
            Some(MofValue::Int(n)) => n.to_string(),
            _ => String::new(),
        },
        Some(c) if c == LITERAL_REAL => match get(literal_real::VALUE) {
            Some(MofValue::Real(n)) => n.to_string(),
            _ => String::new(),
        },
        Some(c) if c == LITERAL_BOOLEAN => get(literal_boolean::VALUE).and_then(|b| b.as_bool()).map(|b| b.to_string()).unwrap_or_default(),
        Some(c) if c == LITERAL_UNLIMITED_NATURAL => match get(literal_unlimited_natural::VALUE) {
            Some(MofValue::Unlimited(None)) => "*".into(),
            Some(MofValue::Unlimited(Some(n))) => n.to_string(),
            _ => String::new(),
        },
        Some(c) if c == LITERAL_STRING => {
            get(literal_string::VALUE).and_then(|s| s.as_str().map(|s| held(s).replace('"', "\\\""))).unwrap_or_default()
        }
        Some(c) if c == INSTANCE_VALUE => {
            let name = |l: Obj| crate::figures::shared_name(store, l).map(|n| held(&n));
            one(store, v, instance_value::INSTANCE).and_then(name).unwrap_or_default()
        }
        Some(c) if c == OPAQUE_EXPRESSION => store.walk(v, opaque_expression::BODY).next().and_then(|s| s.as_str().map(&held)).unwrap_or_default(),
        _ => String::new(),
    }
}

pub fn show(store: &Store, v: Obj) -> String {
    show_within(store, v, usize::MAX)
}

const MAX_EMPTY_PARTS: usize = 1000;

pub fn show_within(store: &Store, v: Obj, chars: usize) -> String {
    let mut words = Words::new(chars);
    write_value(store, v, MAX_DEPTH, &mut words);
    words.text
}

struct Words {
    text: String,
    room: usize,
}

impl Words {
    fn new(chars: usize) -> Words {
        Words { text: String::new(), room: chars }
    }

    fn push(&mut self, s: &str) {
        for c in s.chars().take(self.room) {
            self.text.push(c);
            self.room = self.room.saturating_sub(1);
        }
    }

    fn is_full(&self) -> bool {
        self.room == 0
    }
}

fn write_value(store: &Store, v: Obj, depth: usize, words: &mut Words) {
    let Ok(class) = store.class_of(v) else { return };
    match class {
        c if c == LITERAL_NULL => words.push("null"),
        c if c == LITERAL_STRING => {
            words.push("\"");
            words.push(&text_within(store, v, words.room));
            words.push("\"");
        }
        _ => {
            let before = words.text.len();
            write_said(store, v, depth, words);
            if words.text.len() == before {
                words.push(&store.universe().class_name(class));
            }
        }
    }
}

fn write_said(store: &Store, v: Obj, depth: usize, words: &mut Words) {
    let inner = |v: Obj, words: &mut Words| match depth.checked_sub(1) {
        Some(depth) => write_value(store, v, depth, words),
        None => words.push("…"),
    };
    let under = |prop, words: &mut Words| one(store, v, prop).into_iter().for_each(|v| inner(v, words));
    let ends = |min, max, words: &mut Words| {
        if one(store, v, min).or_else(|| one(store, v, max)).is_some() {
            under(min, words);
            words.push("..");
            under(max, words);
        }
    };
    let held = |prop| store.walk(v, prop).filter_map(|x| x.as_ref()).filter(|x| store.is_alive(*x));
    match store.class_of(v).ok() {
        Some(c) if c == OPAQUE_EXPRESSION => {
            let mut languages = store.walk(v, opaque_expression::LANGUAGE);
            for (at, body) in store.walk(v, opaque_expression::BODY).enumerate() {
                if words.is_full() {
                    break;
                }
                if at > 0 {
                    words.push("; ");
                }
                if let Some(l) = languages.next().as_ref().and_then(MofValue::as_str).filter(|l| !l.is_empty()) {
                    words.push("{");
                    words.push(l);
                    words.push("} ");
                }
                words.push(body.as_str().unwrap_or_default());
            }
        }
        Some(c) if c == EXPRESSION => {
            words.push(store.get(v, expression::SYMBOL).ok().as_ref().and_then(MofValue::as_str).unwrap_or_default());
            let mut any = false;
            for operand in held(expression::OPERAND) {
                if words.is_full() {
                    break;
                }
                words.push(if any { ", " } else { "(" });
                inner(operand, words);
                any = true;
            }
            if any {
                words.push(")");
            }
        }
        Some(c) if c == STRING_EXPRESSION => {
            let parts =
                if held(string_expression::SUB_EXPRESSION).next().is_some() { string_expression::SUB_EXPRESSION } else { expression::OPERAND };
            let most = words.room.saturating_add(MAX_EMPTY_PARTS);
            for (at, part) in held(parts).enumerate() {
                if words.is_full() {
                    break;
                }
                if at == most {
                    words.push("…");
                    break;
                }
                if store.class_of(part).ok() == Some(LITERAL_STRING) {
                    words.push(&text_within(store, part, words.room));
                } else {
                    inner(part, words);
                }
            }
        }
        Some(c) if c == TIME_EXPRESSION => under(time_expression::EXPR, words),
        Some(c) if c == DURATION => under(duration::EXPR, words),
        Some(c) if c == INTERVAL => ends(interval::MIN, interval::MAX, words),
        Some(c) if c == DURATION_INTERVAL => ends(duration_interval::MIN, duration_interval::MAX, words),
        Some(c) if c == TIME_INTERVAL => ends(time_interval::MIN, time_interval::MAX, words),
        Some(c) if c == INSTANCE_VALUE => match one(store, v, instance_value::INSTANCE) {
            Some(n) if crate::data_values::is_data_value(store, n) => write_data(store, n, depth, words),
            Some(i) => write_object(store, i, words),
            None => {}
        },
        _ => words.push(&text_within(store, v, words.room)),
    }
}

fn write_data(store: &Store, n: Obj, depth: usize, words: &mut Words) {
    words.push("(");
    for (at, s) in crate::objects::slots(store, n).into_iter().enumerate() {
        if words.is_full() {
            break;
        }
        if at > 0 {
            words.push(", ");
        }
        words.push(&crate::slots::feature_of(store, s).map(|f| name_of(store, f)).unwrap_or_default());
        words.push(" =");
        for (i, v) in crate::objects::values_of(store, s).enumerate() {
            words.push(if i == 0 { " " } else { ", " });
            match depth.checked_sub(1) {
                Some(depth) => write_value(store, v, depth, words),
                None => words.push("…"),
            }
        }
    }
    words.push(")");
}

fn write_object(store: &Store, o: Obj, words: &mut Words) {
    let shared = |o| crate::figures::shared_name(store, o);
    if let Some(name) = shared(o).filter(|n| !n.is_empty()) {
        return words.push(&name);
    }
    words.push(":");
    let classifiers = store.walk(o, crate::instance_specification::CLASSIFIER).filter_map(|c| c.as_ref()).filter(|c| store.is_alive(*c));
    for (at, c) in classifiers.enumerate() {
        if words.is_full() {
            break;
        }
        words.push(if at == 0 { " " } else { ", " });
        words.push(&shared(c).unwrap_or_default());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOnly {
    pub kind: String,
    pub text: String,
}

pub fn read_only(store: &Store, v: Obj) -> Option<ReadOnly> {
    read_only_within(store, v, usize::MAX)
}

pub(crate) fn read_only_within(store: &Store, v: Obj, chars: usize) -> Option<ReadOnly> {
    let whole = match stored(store, v) {
        None | Some(Value::Instance(_)) => false,
        Some(Value::Opaque(_)) => one_body(store, v),
        Some(_) => true,
    };
    (!whole).then(|| told(store, v, chars))
}

pub(crate) fn told(store: &Store, v: Obj, chars: usize) -> ReadOnly {
    let mut said = Words::new(chars);
    write_said(store, v, MAX_DEPTH, &mut said);
    ReadOnly { kind: store.class_of(v).map(|c| store.universe().class_name(c)).unwrap_or_default(), text: said.text }
}

pub(crate) fn is_too_long(store: &Store, v: Obj) -> bool {
    let long = |text: &MofValue| text.as_str().is_some_and(|text| text.chars().nth(MAX_TEXT).is_some());
    let at = |prop| store.get(v, prop).is_ok_and(|text| long(&text));
    match store.class_of(v) {
        Ok(LITERAL_STRING) => at(literal_string::VALUE),
        Ok(OPAQUE_EXPRESSION) => store.walk(v, opaque_expression::BODY).any(|body| long(&body)),
        _ => false,
    }
}

fn one_body(store: &Store, v: Obj) -> bool {
    let count = |prop| store.list_len(v, prop).unwrap_or_default();
    count(opaque_expression::BODY) == 1 && count(opaque_expression::LANGUAGE) == 0 && one(store, v, opaque_expression::BEHAVIOR).is_none()
}

fn kept_as(value: &Value) -> (ClassId, Option<(PropId, MofValue)>) {
    let (class, prop, held) = match value {
        Value::Integer(n) => (LITERAL_INTEGER, literal_integer::VALUE, MofValue::Int(*n)),
        Value::Real(n) => (LITERAL_REAL, literal_real::VALUE, MofValue::Real(*n)),
        Value::Boolean(b) => (LITERAL_BOOLEAN, literal_boolean::VALUE, MofValue::Bool(*b)),
        Value::Unlimited(n) => (LITERAL_UNLIMITED_NATURAL, literal_unlimited_natural::VALUE, MofValue::Unlimited(*n)),
        Value::String(s) => (LITERAL_STRING, literal_string::VALUE, MofValue::str(s)),
        Value::Literal(i) | Value::Instance(i) => (INSTANCE_VALUE, instance_value::INSTANCE, MofValue::Ref(*i)),
        Value::Opaque(s) => (OPAQUE_EXPRESSION, opaque_expression::BODY, MofValue::str(s)),
        Value::Null => return (LITERAL_NULL, None),
        Value::Data(_) => return (INSTANCE_VALUE, None),
    };
    (class, Some((prop, held)))
}

pub fn make(store: &mut Store, value: &Value, ty: Option<Obj>) -> Result<Obj, CommandError> {
    if let Value::Data(data) = value {
        return crate::data_values::make(store, data, ty);
    }
    let (class, held) = kept_as(value);
    let o = store.create(class).map_err(fail)?;
    hold(store, o, held, ty)?;
    Ok(o)
}

pub(crate) fn write(store: &mut Store, v: Obj, value: &Value, ty: Option<Obj>) -> Result<bool, CommandError> {
    if let Value::Data(data) = value {
        return crate::data_values::write(store, v, data, ty);
    }
    let (class, held) = kept_as(value);
    if store.class_of(v).ok() != Some(class) || crate::data_values::named_by(store, v).is_some() {
        return Ok(false);
    }
    if !says(store, v, value) {
        hold(store, v, held, ty)?;
    }
    Ok(true)
}

pub(crate) fn says(store: &Store, v: Obj, value: &Value) -> bool {
    let whole = store.class_of(v).ok() != Some(OPAQUE_EXPRESSION) || one_body(store, v);
    whole && stored(store, v).as_ref() == Some(value)
}

fn hold(store: &mut Store, v: Obj, held: Option<(PropId, MofValue)>, ty: Option<Obj>) -> Result<(), CommandError> {
    match held {
        Some((prop, body)) if prop == opaque_expression::BODY => {
            for list in [opaque_expression::BODY, opaque_expression::LANGUAGE] {
                while store.list_len(v, list).map_err(fail)? > 0 {
                    store.remove_at(v, list, 0).map_err(fail)?;
                }
            }
            store.set(v, opaque_expression::BEHAVIOR, MofValue::Null).map_err(fail)?;
            store.push(v, prop, body).map_err(fail)?;
        }
        Some((prop, value)) => store.set(v, prop, value).map_err(fail)?,
        None => {}
    }
    store.set(v, typed_element::TYPE, ty.map_or(MofValue::Null, MofValue::Ref)).map_err(fail)
}

pub fn stored(store: &Store, v: Obj) -> Option<Value> {
    let get = |prop| store.get(v, prop).ok();
    Some(match store.class_of(v).ok()? {
        c if c == LITERAL_INTEGER => Value::Integer(match get(literal_integer::VALUE)? {
            MofValue::Int(n) => n,
            _ => return None,
        }),
        c if c == LITERAL_REAL => Value::Real(match get(literal_real::VALUE)? {
            MofValue::Real(n) => n,
            _ => return None,
        }),
        c if c == LITERAL_BOOLEAN => Value::Boolean(get(literal_boolean::VALUE)?.as_bool()?),
        c if c == LITERAL_UNLIMITED_NATURAL => Value::Unlimited(match get(literal_unlimited_natural::VALUE)? {
            MofValue::Unlimited(n) => n,
            _ => return None,
        }),
        c if c == LITERAL_STRING => Value::String(get(literal_string::VALUE)?.as_str()?.to_string()),
        c if c == INSTANCE_VALUE => {
            let i = one(store, v, instance_value::INSTANCE)?;
            if store.class_of(i).ok() == Some(ENUMERATION_LITERAL) { Value::Literal(i) } else { Value::Instance(i) }
        }
        c if c == OPAQUE_EXPRESSION => Value::Opaque(text(store, v)),
        c if c == LITERAL_NULL => Value::Null,
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Integer(i64),
    Real(u64),
    Boolean(bool),
    Unlimited(Option<u64>),
    String(String),
    Instance(Obj),
    Opaque { bodies: Vec<String>, languages: Vec<String>, behavior: Option<Obj> },
    Null,
    Unread(Obj),
    Data(Vec<(Option<Obj>, Vec<Key>)>),
}

pub(crate) fn key(store: &Store, v: Obj) -> Key {
    key_within(store, v, crate::data_values::KEY_DEPTH)
}

pub(crate) fn key_within(store: &Store, v: Obj, depth: usize) -> Key {
    if let Some(n) = crate::data_values::named_by(store, v) {
        return Key::Data(crate::data_values::key(store, n, depth));
    }
    match stored(store, v) {
        Some(Value::Integer(n)) => Key::Integer(n),
        Some(Value::Real(n)) => Key::Real(if n == 0.0 { 0 } else { n.to_bits() }),
        Some(Value::Boolean(b)) => Key::Boolean(b),
        Some(Value::Unlimited(n)) => Key::Unlimited(n),
        Some(Value::String(s)) => Key::String(s),
        Some(Value::Literal(i) | Value::Instance(i)) => Key::Instance(i),
        Some(Value::Opaque(_)) => {
            let texts = |prop| store.walk(v, prop).map(|s| s.as_str().unwrap_or_default().to_string()).collect();
            Key::Opaque {
                bodies: texts(opaque_expression::BODY),
                languages: texts(opaque_expression::LANGUAGE),
                behavior: one(store, v, opaque_expression::BEHAVIOR),
            }
        }
        Some(Value::Null) => Key::Null,
        Some(Value::Data(_)) | None => Key::Unread(v),
    }
}
