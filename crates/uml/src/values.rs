//! A value typed as text, read by its type and kept as a UML value specification (AR-935): a
//! property's default (AR-126) and a stereotype's value (AR-135) are read, kept and written alike.
//!
//! An Integer's value is read as a whole number, a Real's as a number, a Boolean's as true or false,
//! an UnlimitedNatural's as a whole number of 0 or more or `*`, a String's as any text, an inner
//! double quote typed and written `\"` as UML 2.5.1 (8.2.4) has it, an enumeration's as one of its
//! literals, kept as an InstanceValue that refers to the literal; any other type, or none, takes the
//! text as an opaque expression's body ([`ValueForm`], [`parse`]).
//! Each is kept as the value specification of its kind, typed by the feature's type ([`make`]), and
//! read back as it was read ([`stored`]), as it is typed ([`text`]) and as a card writes it
//! ([`show`]). An InstanceValue that refers to an instance other than a literal reads back as that
//! instance (UML 2.5.1, 8.6.22). Null is a value of its own, kept as a LiteralNull and written
//! `null`; no text reads as it, so null typed for a String is the String `null`. A value that no
//! text typed in its place keeps whole, as a file may hold one, is read only, told with its
//! metaclass and what it says ([`read_only`], AR-952).

use archforge_engine::{CommandError, DefaultKind, Reason, WholeLimit};
use archforge_mof::{ClassId, Obj, PropId, Store, Value as MofValue};

use crate::commands::{fail, name_of, refuse, short};
use crate::{
    DURATION, DURATION_INTERVAL, ENUMERATION, ENUMERATION_LITERAL, EXPRESSION, INSTANCE_VALUE, INTERVAL, LITERAL_BOOLEAN, LITERAL_INTEGER,
    LITERAL_NULL, LITERAL_REAL, LITERAL_STRING, LITERAL_UNLIMITED_NATURAL, OPAQUE_EXPRESSION, STRING_EXPRESSION, TIME_EXPRESSION, TIME_INTERVAL,
    duration, duration_interval, expression, instance_value, interval, literal_boolean, literal_integer, literal_real, literal_string,
    literal_unlimited_natural, opaque_expression, string_expression, time_expression, time_interval, typed_element,
};

/// The longest value, in characters.
pub const MAX_TEXT: usize = 1000;
/// The most literals a refusal lists as the accepted ones.
const LISTED: usize = 12;
/// How deep a value inside a value is written ([`said`]): an interval refers to its two ends, so a
/// file may close a circle of them.
const MAX_DEPTH: usize = 8;

/// The live element `o` names under the single reference `prop`, when it names one.
fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

/// How a value is read, by its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueForm {
    /// The built-in Integer: a whole number.
    Integer,
    /// The built-in Real: a number.
    Real,
    /// The built-in Boolean: true or false.
    Boolean,
    /// The built-in UnlimitedNatural: a whole number of 0 or more, or `*`.
    UnlimitedNatural,
    /// The built-in String: any text.
    String,
    /// An enumeration: one of its literals.
    Enumeration(Obj),
    /// Any other type, or none: the text of an opaque expression.
    Opaque,
}

impl ValueForm {
    /// The form of the built-in type named `name`, exactly; none for any other name.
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

    /// The form a value of the type `ty` is read in; none is read as text.
    pub fn of(store: &Store, ty: Option<Obj>) -> ValueForm {
        match ty {
            Some(t) if crate::members::is_built_in(store, t) => ValueForm::built_in(&name_of(store, t)).unwrap_or(ValueForm::Opaque),
            Some(t) if store.class_of(t).ok() == Some(ENUMERATION) => ValueForm::Enumeration(t),
            _ => ValueForm::Opaque,
        }
    }

    /// What the form accepts, as a default's refusal says it: the type and an example, or an
    /// enumeration's literals.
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

/// How values of `feature` are read: by its type.
pub fn form_of(store: &Store, feature: Obj) -> ValueForm {
    ValueForm::of(store, one(store, feature, typed_element::TYPE))
}

/// A value as it is kept, read from its text.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Integer(i64),
    Real(f64),
    Boolean(bool),
    /// None is `*`.
    Unlimited(Option<u64>),
    String(String),
    /// The literal of an enumeration, kept as an InstanceValue that refers to it.
    Literal(Obj),
    /// An InstanceSpecification other than a literal, kept as an InstanceValue that refers to it.
    Instance(Obj),
    /// An opaque expression's body.
    Opaque(String),
    /// The absence of a value said explicitly, which no text reads as.
    Null,
}

/// Why a typed value does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    /// Longer than [`MAX_TEXT`] characters.
    TooLong,
    /// Not of the form its type accepts: the value as typed, cut short, and the form.
    Malformed(String, ValueForm),
    /// An Integer's or an UnlimitedNatural's whole number past what a signed 64-bit number holds,
    /// which keeps it: the value as typed, cut short, and the limit it lies past.
    PastLimit(String, WholeLimit),
}

/// The limit a whole number lies past, as a refusal says it: `larger than the largest Integer,
/// 9223372036854775807`.
pub(crate) fn past(limit: WholeLimit) -> String {
    match limit {
        WholeLimit::IntegerMax { max } => format!("larger than the largest Integer, {max}"),
        WholeLimit::IntegerMin { min } => format!("smaller than the smallest Integer, {min}"),
        WholeLimit::UnlimitedNaturalMax { max } => format!("larger than the largest UnlimitedNatural, {max}; * stands for no limit"),
    }
}

impl ValueError {
    /// Why, as a default's refusal says it: the value and the form its type accepts, or the limit
    /// it lies past.
    pub fn said(&self, store: &Store) -> String {
        match self {
            ValueError::TooLong => format!("the default value is longer than {MAX_TEXT} characters; a default is at most {MAX_TEXT}"),
            ValueError::Malformed(value, form) => format!("the default value {value:?} does not read: {}", form.accepted(store)),
            ValueError::PastLimit(value, limit) => format!("the default value {value:?} is {}", past(*limit)),
        }
    }

    /// Why, typed for an interface to say of a default: the most characters, the value and what
    /// its type's default is, or the value and the limit it lies past.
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

    /// The refusal of the default under `default`: [`ValueError::said`], its reason typed.
    pub fn refusal(&self, store: &Store) -> CommandError {
        refuse("default", self.said(store)).because(self.reason(store))
    }
}

/// Whether `s` is a whole number as a value writes one: an optional sign, then digits.
fn whole(s: &str) -> bool {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// The value typed as `text`, read in `form`: none for an empty text (or one of spaces alone).
/// Whitespace around a number, a Boolean or a literal is dropped; a String's text is kept as typed
/// but for each `\"`, which reads as `"`, every other character, a backslash too, kept as it is;
/// an expression's text is kept as typed. An Integer's or an UnlimitedNatural's whole number past
/// what a signed 64-bit number holds is refused as past that limit ([`ValueError::PastLimit`]).
pub fn parse(store: &Store, form: ValueForm, text: &str) -> Result<Option<Value>, ValueError> {
    read(store, form, text, true)
}

/// The value specification `v` read again in `form`, from its own text rather than the text typed
/// for it: a String's text as it is kept, never escaped, so a value kept across a change of type
/// keeps every character it had. Null is null in every form.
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

/// [`parse`] of `text`, a String's `\"` read as `"` when `escaped`.
fn read(store: &Store, form: ValueForm, text: &str, escaped: bool) -> Result<Option<Value>, ValueError> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    // A String is held to the limit as it is kept, its `\"` read as `"`: as it is typed, its
    // escapes would make a kept String of the most characters too long to send back.
    let text = match form {
        ValueForm::String if escaped => std::borrow::Cow::Owned(text.replace("\\\"", "\"")),
        _ => std::borrow::Cow::Borrowed(text),
    };
    if text.chars().count() > MAX_TEXT {
        return Err(ValueError::TooLong);
    }
    let bad = || ValueError::Malformed(short(t), form);
    // A whole number that does not parse as a signed 64-bit one lies past its limit.
    let past = |limit| ValueError::PastLimit(short(t), limit);
    Ok(Some(match form {
        ValueForm::Integer if whole(t) => {
            let limit = if t.starts_with('-') { WholeLimit::IntegerMin { min: i64::MIN } } else { WholeLimit::IntegerMax { max: i64::MAX } };
            Value::Integer(t.parse::<i64>().map_err(|_| past(limit))?)
        }
        ValueForm::Integer => return Err(bad()),
        ValueForm::Real => {
            // Digits, a point, an exponent and signs only: never inf or NaN, and always finite.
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
            let wanted = t.to_lowercase();
            let l = crate::commands::literals(store, e).into_iter().find(|l| name_of(store, *l).to_lowercase() == wanted).ok_or_else(bad)?;
            Value::Literal(l)
        }
    }))
}

/// A value specification `v` as it is typed: a number, true or false, `*`, a String's text with each
/// inner `"` written `\"`, a literal's name or an expression's text; empty for null, which no text
/// typed gives, and for any other.
pub fn text(store: &Store, v: Obj) -> String {
    text_within(store, v, usize::MAX)
}

/// The first `chars` characters of `s`, all of it for `usize::MAX`.
fn start_of(s: &str, chars: usize) -> String {
    if chars == usize::MAX { s.to_string() } else { s.chars().take(chars).collect() }
}

/// [`text`] holding at most `chars` characters of a string the model holds, a String's text (its
/// quotes escaped after the cut), a literal's name or an expression's text, read by reference: a
/// row cut shorter reads no more of it.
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
        Some(c) if c == OPAQUE_EXPRESSION => {
            // Its first body, walked to: the rest are never read.
            store.walk(v, opaque_expression::BODY).next().and_then(|s| s.as_str().map(&held)).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// A value specification `v` as a card writes it: a String's text, its inner quotes escaped, in
/// double quotes; null as `null`; a read-only value as what it says ([`read_only`]), or its
/// metaclass when it says nothing; any other as it is typed. Never empty.
pub fn show(store: &Store, v: Obj) -> String {
    shown(store, v, MAX_DEPTH, usize::MAX)
}

/// [`show`] holding at most `chars` characters of each string the model holds, in its quotes for a
/// String: a row cut shorter reads no more of it ([`text_within`]).
pub(crate) fn show_within(store: &Store, v: Obj, chars: usize) -> String {
    shown(store, v, MAX_DEPTH, chars)
}

/// [`show_within`] of a value `depth` values above the deepest one written.
fn shown(store: &Store, v: Obj, depth: usize, chars: usize) -> String {
    let Ok(class) = store.class_of(v) else { return String::new() };
    match class {
        c if c == LITERAL_NULL => "null".into(),
        c if c == LITERAL_STRING => format!("\"{}\"", text_within(store, v, chars)),
        _ => {
            let said = said(store, v, depth, chars);
            if said.is_empty() { store.universe().class_name(class) } else { said }
        }
    }
}

/// What a value specification `v` says, as UML writes it (UML 2.5.1, 8.3 to 8.5): each body of an
/// opaque expression behind its language, `{OCL} a > 0; {Java} a.positive()`; an expression's symbol
/// with its operands, `plus(1, x)`; a string expression's parts as one text; the value inside a
/// time or duration value; an interval's ends, `1..5`; the name of the instance an InstanceValue
/// names, or its header when it has none; any other as it is typed. Empty when it says nothing. It
/// holds at most `chars` characters of each string the model holds.
fn said(store: &Store, v: Obj, depth: usize, chars: usize) -> String {
    let inner = |v: Obj| depth.checked_sub(1).map_or_else(|| "…".to_string(), |d| shown(store, v, d, chars));
    let under = |prop| one(store, v, prop).map(inner).unwrap_or_default();
    let ends = |min, max| match (under(min), under(max)) {
        (min, max) if min.is_empty() && max.is_empty() => String::new(),
        (min, max) => format!("{min}..{max}"),
    };
    let listed = |prop| store.list(v, prop).unwrap_or_default();
    let held = |prop| listed(prop).iter().filter_map(MofValue::as_ref).filter(|x| store.is_alive(*x)).collect::<Vec<_>>();
    match store.class_of(v).ok() {
        Some(c) if c == OPAQUE_EXPRESSION => {
            let languages = listed(opaque_expression::LANGUAGE);
            let language = |at: usize| languages.get(at).and_then(|l| l.as_str()).filter(|l| !l.is_empty());
            let bodies = listed(opaque_expression::BODY);
            let body = |(at, b): (usize, &MofValue)| {
                let b = start_of(b.as_str().unwrap_or_default(), chars);
                language(at).map_or_else(|| b.clone(), |l| format!("{{{l}}} {b}"))
            };
            bodies.iter().enumerate().map(body).collect::<Vec<_>>().join("; ")
        }
        Some(c) if c == EXPRESSION => {
            let symbol = store.get(v, expression::SYMBOL).ok().and_then(|s| s.as_str().map(str::to_string)).unwrap_or_default();
            let operands: Vec<String> = held(expression::OPERAND).into_iter().map(inner).collect();
            if operands.is_empty() { symbol } else { format!("{symbol}({})", operands.join(", ")) }
        }
        Some(c) if c == STRING_EXPRESSION => {
            let part = |p: Obj| match store.class_of(p).ok() {
                Some(c) if c == LITERAL_STRING => text_within(store, p, chars),
                _ => inner(p),
            };
            let parts = Some(held(string_expression::SUB_EXPRESSION)).filter(|s| !s.is_empty()).unwrap_or_else(|| held(expression::OPERAND));
            parts.into_iter().map(part).collect()
        }
        Some(c) if c == TIME_EXPRESSION => under(time_expression::EXPR),
        Some(c) if c == DURATION => under(duration::EXPR),
        Some(c) if c == INTERVAL => ends(interval::MIN, interval::MAX),
        Some(c) if c == DURATION_INTERVAL => ends(duration_interval::MIN, duration_interval::MAX),
        Some(c) if c == TIME_INTERVAL => ends(time_interval::MIN, time_interval::MAX),
        Some(c) if c == INSTANCE_VALUE => one(store, v, instance_value::INSTANCE).map(|i| crate::links::object_said(store, i)).unwrap_or_default(),
        _ => text_within(store, v, chars),
    }
}

/// A value that no text typed in its place keeps whole ([`read_only`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOnly {
    /// Its metaclass's name, `Expression`.
    pub kind: String,
    /// What it says, as UML writes it, `plus(1, x)`; empty when it says nothing.
    pub text: String,
}

/// The value specification `v` told as a value that no text typed in its place keeps whole, as a
/// file may hold one: an opaque expression of no body, of several or of one in a language, or one a
/// behavior gives; an InstanceValue of an object, which no text names; and any kind [`stored`] does
/// not read, an expression, a time or duration value or an interval among them. None for a value its
/// own text ([`text`]) gives back, and for null.
pub fn read_only(store: &Store, v: Obj) -> Option<ReadOnly> {
    let whole = match stored(store, v) {
        None | Some(Value::Instance(_)) => false,
        Some(Value::Opaque(_)) => one_body(store, v),
        Some(_) => true,
    };
    let class = store.class_of(v).ok().filter(|_| !whole)?;
    Some(ReadOnly { kind: store.universe().class_name(class), text: said(store, v, MAX_DEPTH, usize::MAX) })
}

/// A value as it may be given again: null, the text that gives it, or one no text gives back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    Null,
    /// As it is typed ([`text`]).
    Text(String),
    ReadOnly(ReadOnly),
}

/// How the value specification `v` may be given again.
pub fn held(store: &Store, v: Obj) -> Held {
    match read_only(store, v) {
        Some(whole) => Held::ReadOnly(whole),
        None if stored(store, v) == Some(Value::Null) => Held::Null,
        None => Held::Text(text(store, v)),
    }
}

/// Whether the opaque expression `v` is the one body [`Value::Opaque`] holds, and nothing else.
fn one_body(store: &Store, v: Obj) -> bool {
    let count = |prop| store.list_len(v, prop).unwrap_or_default();
    count(opaque_expression::BODY) == 1 && count(opaque_expression::LANGUAGE) == 0 && one(store, v, opaque_expression::BEHAVIOR).is_none()
}

/// The metaclass that keeps `value`, with its property that holds it and what that holds; no
/// property for null, which its metaclass alone says.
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
    };
    (class, Some((prop, held)))
}

/// A new value specification holding `value`, typed by `ty` (none for none), owned by nothing yet:
/// a literal of its kind, a LiteralNull for null, an InstanceValue for an enumeration's literal or
/// another instance, an opaque expression for any other text.
pub fn make(store: &mut Store, value: &Value, ty: Option<Obj>) -> Result<Obj, CommandError> {
    let (class, held) = kept_as(value);
    let o = store.create(class).map_err(fail)?;
    hold(store, o, held, ty)?;
    Ok(o)
}

/// Writes `value`, typed by `ty`, into the value specification `v`, which keeps its id, while `v` is
/// of the metaclass that keeps `value`; gives whether it is. A `v` that says `value` already is left
/// as it is.
pub(crate) fn write(store: &mut Store, v: Obj, value: &Value, ty: Option<Obj>) -> Result<bool, CommandError> {
    let (class, held) = kept_as(value);
    if store.class_of(v).ok() != Some(class) {
        return Ok(false);
    }
    let whole = class != OPAQUE_EXPRESSION || one_body(store, v);
    if !whole || stored(store, v).as_ref() != Some(value) {
        hold(store, v, held, ty)?;
    }
    Ok(true)
}

/// Gives the value specification `v` the value `held` ([`kept_as`]) in place of the one it has, an
/// opaque expression's every body, language and behavior among it, and the type `ty`.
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

/// The value specification `v` as [`parse`] would give it back, an InstanceValue as the literal it
/// refers to or, for any other instance, as [`Value::Instance`], a LiteralNull as [`Value::Null`];
/// none for one of another kind.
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

/// What tells one value specification from another, as [`stored`] reads it: its kind and its value,
/// a Real's 0 and -0 alike as they are equal, and an InstanceValue by the instance it refers to,
/// never by the name it shows (AR-948); one that does not read, by itself.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Integer(i64),
    /// A Real's bits.
    Real(u64),
    Boolean(bool),
    Unlimited(Option<u64>),
    String(String),
    Instance(Obj),
    Opaque(String),
    Null,
    Unread(Obj),
}

/// What tells the value specification `v` from another ([`Key`]).
pub(crate) fn key(store: &Store, v: Obj) -> Key {
    match stored(store, v) {
        Some(Value::Integer(n)) => Key::Integer(n),
        Some(Value::Real(n)) => Key::Real(if n == 0.0 { 0 } else { n.to_bits() }),
        Some(Value::Boolean(b)) => Key::Boolean(b),
        Some(Value::Unlimited(n)) => Key::Unlimited(n),
        Some(Value::String(s)) => Key::String(s),
        Some(Value::Literal(i) | Value::Instance(i)) => Key::Instance(i),
        Some(Value::Opaque(s)) => Key::Opaque(s),
        Some(Value::Null) => Key::Null,
        None => Key::Unread(v),
    }
}
