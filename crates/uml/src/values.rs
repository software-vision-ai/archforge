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
//! metaclass and what it says ([`read_only`], AR-952). An object a value names is read by what holds
//! the value: an object's slot, whose feature takes objects ([`crate::slots::object_type`], AR-955),
//! reads one from its id or its name, while nothing typed for a default or a stereotype's value
//! names one.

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
    /// A value of a data type given field by field, kept as an InstanceValue that names a data value
    /// ([`crate::data_values`], AR-949).
    Data(Box<crate::data_values::DataValue>),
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
    show_within(store, v, usize::MAX)
}

/// The most parts of a string expression read that write nothing, past which a value cut short ends in
/// an ellipsis.
const MAX_EMPTY_PARTS: usize = 1000;

/// The first `chars` characters of [`show`]. Nothing past them is read, a string, a body or an
/// operand among it, nor more than a thousand empty parts of one string expression, so a row cut
/// shorter costs no more however large the value is.
pub fn show_within(store: &Store, v: Obj, chars: usize) -> String {
    let mut words = Words::new(chars);
    write_value(store, v, MAX_DEPTH, &mut words);
    words.text
}

/// What a value is written into: text with room for so many characters more, which drops the rest.
struct Words {
    text: String,
    room: usize,
}

impl Words {
    /// No text yet, with room for `chars` characters.
    fn new(chars: usize) -> Words {
        Words { text: String::new(), room: chars }
    }

    /// Writes as much of `s` as there is room for.
    fn push(&mut self, s: &str) {
        for c in s.chars().take(self.room) {
            self.text.push(c);
            self.room = self.room.saturating_sub(1);
        }
    }

    /// Whether nothing more is written.
    fn is_full(&self) -> bool {
        self.room == 0
    }
}

/// Writes `v` as [`show`] has it, `depth` values above the deepest one written.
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

/// Writes what a value specification `v` says, as UML writes it (UML 2.5.1, 8.3 to 8.5): each body of
/// an opaque expression behind its language, `{OCL} a > 0; {Java} a.positive()`; an expression's
/// symbol with its operands, `plus(1, x)`; a string expression's parts as one text; the value inside
/// a time or duration value; an interval's ends, `1..5`; the name of the instance an InstanceValue
/// names, or its header when it has none; any other as it is typed. Nothing when it says nothing.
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
            // Any other part writes a character at least.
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

/// Writes the data value `n` as a card writes it (AR-949), each field it has a slot for and its values in
/// parentheses, `(street = "1 Main St", city = "Springfield")`, `depth` values above the deepest one written.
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

/// Writes an object as [`crate::links::object_said`] has it, its name, or its header, `: Person`, when
/// it has none, reading no name further than there is room for.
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
/// behavior gives; an InstanceValue of an object, which only a slot that takes objects reads
/// ([`crate::slots::read_back`]); and any kind [`stored`] does
/// not read, an expression, a time or duration value or an interval among them. None for a value its
/// own text ([`text`]) gives back, and for null.
pub fn read_only(store: &Store, v: Obj) -> Option<ReadOnly> {
    read_only_within(store, v, usize::MAX)
}

/// [`read_only`] with the first `chars` characters of what it says, and nothing past them read.
pub(crate) fn read_only_within(store: &Store, v: Obj, chars: usize) -> Option<ReadOnly> {
    let whole = match stored(store, v) {
        None | Some(Value::Instance(_)) => false,
        Some(Value::Opaque(_)) => one_body(store, v),
        Some(_) => true,
    };
    (!whole).then(|| told(store, v, chars))
}

/// The value specification `v`, of any kind, told by its metaclass and the first `chars` characters of
/// what it says, whether or not its text gives it back.
pub(crate) fn told(store: &Store, v: Obj, chars: usize) -> ReadOnly {
    let mut said = Words::new(chars);
    write_said(store, v, MAX_DEPTH, &mut said);
    ReadOnly { kind: store.class_of(v).map(|c| store.universe().class_name(c)).unwrap_or_default(), text: said.text }
}

/// Whether `v` is a text longer than [`MAX_TEXT`], as a file may give one: no command takes it again.
pub(crate) fn is_too_long(store: &Store, v: Obj) -> bool {
    let long = |text: &MofValue| text.as_str().is_some_and(|text| text.chars().nth(MAX_TEXT).is_some());
    let at = |prop| store.get(v, prop).is_ok_and(|text| long(&text));
    match store.class_of(v) {
        Ok(LITERAL_STRING) => at(literal_string::VALUE),
        Ok(OPAQUE_EXPRESSION) => store.walk(v, opaque_expression::BODY).any(|body| long(&body)),
        _ => false,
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
        Value::Data(_) => return (INSTANCE_VALUE, None),
    };
    (class, Some((prop, held)))
}

/// A new value specification holding `value`, typed by `ty` (none for none), owned by nothing yet:
/// a literal of its kind, a LiteralNull for null, an InstanceValue for an enumeration's literal or
/// another instance, an opaque expression for any other text.
pub fn make(store: &mut Store, value: &Value, ty: Option<Obj>) -> Result<Obj, CommandError> {
    if let Value::Data(data) = value {
        return crate::data_values::make(store, data, ty);
    }
    let (class, held) = kept_as(value);
    let o = store.create(class).map_err(fail)?;
    hold(store, o, held, ty)?;
    Ok(o)
}

/// Writes `value`, typed by `ty`, into the value specification `v`, which keeps its id, while `v` is
/// of the metaclass that keeps `value`; gives whether it is. A `v` that says `value` already is left
/// as it is. A `v` that names a data value is never made to name anything else: it goes, with the data
/// value, through [`crate::data_values::destroy`] where its place is given a new one (AR-949).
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

/// Whether the value specification `v` says `value` already, so that [`write`] leaves it as it is.
pub(crate) fn says(store: &Store, v: Obj, value: &Value) -> bool {
    let whole = store.class_of(v).ok() != Some(OPAQUE_EXPRESSION) || one_body(store, v);
    whole && stored(store, v).as_ref() == Some(value)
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
/// never by the name it shows (AR-948); but an opaque expression, of which [`stored`] reads the first
/// body alone, by all its bodies and languages, in order, and its behavior (AR-939). One that does not
/// read, by itself.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Integer(i64),
    /// A Real's bits.
    Real(u64),
    Boolean(bool),
    Unlimited(Option<u64>),
    String(String),
    Instance(Obj),
    Opaque {
        bodies: Vec<String>,
        languages: Vec<String>,
        behavior: Option<Obj>,
    },
    Null,
    Unread(Obj),
    /// A data value by what each of its fields holds ([`crate::data_values::key`]).
    Data(Vec<(Option<Obj>, Vec<Key>)>),
}

/// What tells the value specification `v` from another ([`Key`]).
pub(crate) fn key(store: &Store, v: Obj) -> Key {
    key_within(store, v, crate::data_values::KEY_DEPTH)
}

/// [`key`], reading data values inside data values no more than `depth` deep.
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
