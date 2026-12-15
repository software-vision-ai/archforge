//! A value typed as text, read by its type's form (AR-935): an Integer's, a Real's, a Boolean's, an
//! UnlimitedNatural's, a String's, an enumeration's and an opaque expression's, each made as a value
//! specification typed by the feature's type, kept as a property's default and read back as it was
//! typed and as a card writes it; an InstanceValue read back as a literal only when it refers to
//! one (AR-943); nothing typed is no value; a value its form does not read, or one too long, is
//! refused naming the value and the form, its reason typed. Null is a value of its own, which no
//! text reads as, and a value no text rewrites without loss is told with its kind and what it says
//! (AR-952).
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_engine::{DefaultKind, Reason, WholeLimit};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value as MofValue};
use archforge_uml::modifiers::{default_shown, default_text, default_within, set_default};
use archforge_uml::values::{
    MAX_TEXT, ReadOnly, Value, ValueError, ValueForm, form_of, make, parse, read_only, reread, show, stored, text, text_within,
};
use archforge_uml::{
    CLASS, DURATION, DURATION_INTERVAL, ENUMERATION, ENUMERATION_LITERAL, EXPRESSION, INSTANCE_SPECIFICATION, INSTANCE_VALUE, INTERVAL, LITERAL_NULL,
    OPAQUE_EXPRESSION, PACKAGE, PRIMITIVE_TYPE, PROPERTY, STRING_EXPRESSION, TIME_EXPRESSION, TIME_INTERVAL, class, duration, duration_interval,
    enumeration, expression, instance_specification, instance_value, interval, named_element, opaque_expression, package, property,
    string_expression, time_expression, time_interval, typed_element,
};

/// A store over the core, the diagrams and UML, its ids counted up.
fn store() -> Store {
    let mut n: u64 = 0;
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

/// A new element of `kind` named `name`, held by `owner` under `prop`.
fn element(st: &mut Store, kind: ClassId, name: &str, owner: Obj, prop: archforge_mof::PropId) -> Obj {
    let e = st.create(kind).unwrap();
    st.set(e, named_element::NAME, MofValue::str(name)).unwrap();
    st.push(owner, prop, MofValue::Ref(e)).unwrap();
    e
}

/// A model of the package Types with the five built-in types, and the package Shop with the
/// enumeration Colour (Red, Green), the enumeration Empty with no literals, and the class Order,
/// which has an attribute typed by each, one typed by Order itself and one untyped.
struct Shop {
    st: Store,
    order: Obj,
    colour: Obj,
    empty: Obj,
}

impl Shop {
    fn new() -> Shop {
        let mut st = store();
        let model = st.create(archforge_core::MODEL).unwrap();
        let types = element(&mut st, PACKAGE, "Types", model, archforge_core::model::MEMBER);
        for name in ["Integer", "Real", "Boolean", "UnlimitedNatural", "String"] {
            element(&mut st, PRIMITIVE_TYPE, name, types, package::PACKAGED_ELEMENT);
        }
        let shop = element(&mut st, PACKAGE, "Shop", model, archforge_core::model::MEMBER);
        let colour = element(&mut st, ENUMERATION, "Colour", shop, package::PACKAGED_ELEMENT);
        for name in ["Red", "Green"] {
            element(&mut st, ENUMERATION_LITERAL, name, colour, enumeration::OWNED_LITERAL);
        }
        let empty = element(&mut st, ENUMERATION, "Empty", shop, package::PACKAGED_ELEMENT);
        let order = element(&mut st, CLASS, "Order", shop, package::PACKAGED_ELEMENT);
        Shop { st, order, colour, empty }
    }

    /// The built-in type named `name`.
    fn built_in(&self, name: &str) -> Obj {
        self.st.alive().find(|o| self.st.class_of(*o).ok() == Some(PRIMITIVE_TYPE) && archforge_core::name_of(&self.st, *o) == name).unwrap()
    }

    /// A new attribute of Order typed by `ty`, untyped for none.
    fn attribute(&mut self, ty: Option<Obj>) -> Obj {
        let p = element(&mut self.st, PROPERTY, "a", self.order, class::OWNED_ATTRIBUTE);
        if let Some(t) = ty {
            self.st.set(p, typed_element::TYPE, MofValue::Ref(t)).unwrap();
        }
        p
    }

    /// A new attribute of Order typed by the built-in type `name`.
    fn typed(&mut self, name: &str) -> Obj {
        let t = self.built_in(name);
        self.attribute(Some(t))
    }
}

/// What a value typed as `typed` reads back as, through every way it is read: the value
/// specification [`make`] made of it, read by [`stored`], [`text`] and [`show`]; then the same value
/// kept as `p`'s default, read by [`default_text`] and [`default_shown`].
#[derive(Debug, PartialEq)]
struct Read {
    value: Value,
    text: String,
    shown: String,
    default_text: String,
    default_shown: Option<String>,
}

/// The type `o` names, none when it names none.
fn type_of(st: &Store, o: Obj) -> Option<Obj> {
    st.get(o, typed_element::TYPE).unwrap().as_ref()
}

/// `typed` read by `p`'s form, made, kept as `p`'s default and read back; the value [`stored`]
/// gives back from either specification is the one read, and each is typed by `p`'s type.
fn read(shop: &mut Shop, p: Obj, typed: &str) -> Read {
    let form = form_of(&shop.st, p);
    let value = parse(&shop.st, form, typed).unwrap_or_else(|e| panic!("{typed:?}: {e:?}")).unwrap_or_else(|| panic!("{typed:?} reads no value"));
    let ty = type_of(&shop.st, p);
    let made = make(&mut shop.st, &value, ty).unwrap();
    assert_eq!((stored(&shop.st, made).as_ref(), type_of(&shop.st, made)), (Some(&value), ty), "{typed:?} made");
    let (text, shown) = (text(&shop.st, made), show(&shop.st, made));
    set_default(&mut shop.st, p, Some(&value)).unwrap();
    let kept = shop.st.get(p, property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!((stored(&shop.st, kept).as_ref(), type_of(&shop.st, kept)), (Some(&value), ty), "{typed:?} kept");
    Read { value, text, shown, default_text: default_text(&shop.st, p), default_shown: default_shown(&shop.st, p) }
}

/// A [`Read`] whose text and shown text are `text` and `shown`.
fn reads(value: Value, text: &str, shown: &str) -> Read {
    Read { value, text: text.into(), shown: shown.into(), default_text: text.into(), default_shown: Some(shown.into()) }
}

/// `typed`, read by `p`'s form, refused: the refusal's sentence, which is `said`, and its reason.
fn refused(shop: &Shop, p: Obj, typed: &str) -> (String, Reason) {
    let e: ValueError = parse(&shop.st, form_of(&shop.st, p), typed).unwrap_err();
    let refusal = e.refusal(&shop.st);
    assert_eq!(refusal.key.as_deref(), Some("default"));
    assert_eq!(refusal.message, e.said(&shop.st));
    assert_eq!(refusal.reason.as_ref(), Some(&e.reason(&shop.st)));
    (e.said(&shop.st), e.reason(&shop.st))
}

/// The reason a default that does not read as `kind` gives for `value`.
fn unread(value: &str, kind: DefaultKind) -> Reason {
    Reason::DefaultUnread { value: value.into(), kind }
}

/// A built-in type is named exactly; a property reads its values by its type: a built-in type's own
/// form, an enumeration's literals, and text for any other type or none.
#[test]
fn the_built_in_types_are_named_exactly_and_every_other_type_reads_as_text() {
    let mut shop = Shop::new();
    assert_eq!(ValueForm::built_in("Integer"), Some(ValueForm::Integer));
    assert_eq!(ValueForm::built_in("UnlimitedNatural"), Some(ValueForm::UnlimitedNatural));
    assert_eq!(ValueForm::built_in("integer"), None);
    assert_eq!(ValueForm::of(&shop.st, Some(shop.colour)), ValueForm::Enumeration(shop.colour));
    assert_eq!(ValueForm::of(&shop.st, None), ValueForm::Opaque);
    let forms = [
        ("Integer", ValueForm::Integer),
        ("Real", ValueForm::Real),
        ("Boolean", ValueForm::Boolean),
        ("UnlimitedNatural", ValueForm::UnlimitedNatural),
        ("String", ValueForm::String),
    ];
    for (name, form) in forms {
        let p = shop.typed(name);
        assert_eq!(form_of(&shop.st, p), form, "{name}");
    }
    let (colour, order) = (shop.colour, shop.order);
    let by_colour = shop.attribute(Some(colour));
    let by_order = shop.attribute(Some(order));
    let untyped = shop.attribute(None);
    assert_eq!(form_of(&shop.st, by_colour), ValueForm::Enumeration(colour));
    assert_eq!(form_of(&shop.st, by_order), ValueForm::Opaque);
    assert_eq!(form_of(&shop.st, untyped), ValueForm::Opaque);
}

/// Nothing typed, or spaces alone, is no value in every form, and a property with no default reads
/// back none.
#[test]
fn nothing_typed_but_spaces_is_no_value_in_any_form() {
    let mut shop = Shop::new();
    let colour = shop.colour;
    let mut ps: Vec<Obj> = ["Integer", "Real", "Boolean", "UnlimitedNatural", "String"].into_iter().map(|n| shop.typed(n)).collect();
    ps.push(shop.attribute(Some(colour)));
    ps.push(shop.attribute(None));
    for p in ps {
        let form = form_of(&shop.st, p);
        assert_eq!(parse(&shop.st, form, ""), Ok(None), "{form:?}");
        assert_eq!(parse(&shop.st, form, "  \t "), Ok(None), "{form:?}");
        assert_eq!(default_text(&shop.st, p), "", "{form:?}");
        assert_eq!(default_shown(&shop.st, p), None, "{form:?}");
    }
}

/// An Integer reads a whole number with an optional sign, written back without the plus or leading
/// zeros; a fraction, an exponent or a word is refused.
#[test]
fn an_integer_reads_a_signed_whole_number() {
    let mut shop = Shop::new();
    let p = shop.typed("Integer");
    assert_eq!(read(&mut shop, p, " 42 "), reads(Value::Integer(42), "42", "42"));
    assert_eq!(read(&mut shop, p, "-7"), reads(Value::Integer(-7), "-7", "-7"));
    assert_eq!(read(&mut shop, p, "+5"), reads(Value::Integer(5), "5", "5"));
    assert_eq!(read(&mut shop, p, "007"), reads(Value::Integer(7), "7", "7"));
    let said = |v: &str| format!("the default value {v:?} does not read: an Integer's default is a whole number, such as 42 or -7");
    for bad in ["4.2", "1e3", "forty", "+"] {
        assert_eq!(refused(&shop, p, bad), (said(bad), unread(bad, DefaultKind::Integer)), "{bad}");
    }
}

/// An Integer is kept as a signed 64-bit number (AR-944): its largest and smallest read, and a
/// whole number one past either, or far past, is refused naming the limit it lies past, its reason
/// typed apart from a value that does not read.
#[test]
fn an_integer_past_a_signed_64_bit_number_is_refused_naming_the_limit() {
    let mut shop = Shop::new();
    let p = shop.typed("Integer");
    let (max, min) = ("9223372036854775807", "-9223372036854775808");
    assert_eq!(read(&mut shop, p, max), reads(Value::Integer(i64::MAX), max, max));
    assert_eq!(read(&mut shop, p, min), reads(Value::Integer(i64::MIN), min, min));
    assert_eq!(read(&mut shop, p, "+9223372036854775807").value, Value::Integer(i64::MAX));
    let above = WholeLimit::IntegerMax { max: i64::MAX };
    let below = WholeLimit::IntegerMin { min: i64::MIN };
    for (bad, limit, said) in [
        ("9223372036854775808", above, "larger than the largest Integer, 9223372036854775807"),
        ("+9223372036854775808", above, "larger than the largest Integer, 9223372036854775807"),
        ("99999999999999999999", above, "larger than the largest Integer, 9223372036854775807"),
        ("-9223372036854775809", below, "smaller than the smallest Integer, -9223372036854775808"),
    ] {
        let reason = Reason::DefaultPastLimit { value: bad.into(), limit };
        assert_eq!(refused(&shop, p, bad), (format!("the default value {bad:?} is {said}"), reason), "{bad}");
    }
}

/// A Real reads a finite number of digits, a point and an exponent, written back as the shortest
/// plain number; infinity, NaN, an overflow or a comma is refused.
#[test]
fn a_real_reads_a_finite_number_and_writes_it_back_plainly() {
    let mut shop = Shop::new();
    let p = shop.typed("Real");
    assert_eq!(read(&mut shop, p, "2.5"), reads(Value::Real(2.5), "2.5", "2.5"));
    assert_eq!(read(&mut shop, p, " -1e3 "), reads(Value::Real(-1000.0), "-1000", "-1000"));
    assert_eq!(read(&mut shop, p, "3"), reads(Value::Real(3.0), "3", "3"));
    assert_eq!(read(&mut shop, p, ".5"), reads(Value::Real(0.5), "0.5", "0.5"));
    let said = |v: &str| format!("the default value {v:?} does not read: a Real's default is a number, such as 2.5 or -1e3");
    for bad in ["inf", "NaN", "1e999", "e", "1,5", "two"] {
        assert_eq!(refused(&shop, p, bad), (said(bad), unread(bad, DefaultKind::Real)), "{bad}");
    }
}

/// A Boolean reads true or false whatever the case, written back in lower case.
#[test]
fn a_boolean_reads_true_or_false_whatever_the_case() {
    let mut shop = Shop::new();
    let p = shop.typed("Boolean");
    assert_eq!(read(&mut shop, p, "true"), reads(Value::Boolean(true), "true", "true"));
    assert_eq!(read(&mut shop, p, " FALSE "), reads(Value::Boolean(false), "false", "false"));
    assert_eq!(read(&mut shop, p, "True"), reads(Value::Boolean(true), "true", "true"));
    let said = |v: &str| format!("the default value {v:?} does not read: a Boolean's default is true or false");
    for bad in ["yes", "1", "t"] {
        assert_eq!(refused(&shop, p, bad), (said(bad), unread(bad, DefaultKind::Boolean)), "{bad}");
    }
}

/// An UnlimitedNatural reads `*` or a whole number of 0 or more that a signed 64-bit column holds;
/// a sign or a fraction is refused as not read, and a larger number as past the largest kept,
/// naming it (AR-944).
#[test]
fn an_unlimited_natural_reads_a_whole_number_of_zero_or_more_or_a_star() {
    let mut shop = Shop::new();
    let p = shop.typed("UnlimitedNatural");
    assert_eq!(read(&mut shop, p, "*"), reads(Value::Unlimited(None), "*", "*"));
    assert_eq!(read(&mut shop, p, " 0 "), reads(Value::Unlimited(Some(0)), "0", "0"));
    assert_eq!(read(&mut shop, p, "7"), reads(Value::Unlimited(Some(7)), "7", "7"));
    let most = "9223372036854775807";
    assert_eq!(read(&mut shop, p, most), reads(Value::Unlimited(Some(9_223_372_036_854_775_807)), most, most));
    let said = |v: &str| format!("the default value {v:?} does not read: an UnlimitedNatural's default is a whole number of 0 or more, or *");
    for bad in ["-1", "+3", "**", "1.5", "-9223372036854775809"] {
        assert_eq!(refused(&shop, p, bad), (said(bad), unread(bad, DefaultKind::UnlimitedNatural)), "{bad}");
    }
    let limit = WholeLimit::UnlimitedNaturalMax { max: i64::MAX };
    for bad in ["9223372036854775808", "18446744073709551616"] {
        let said = format!("the default value {bad:?} is larger than the largest UnlimitedNatural, 9223372036854775807; * stands for no limit");
        assert_eq!(refused(&shop, p, bad), (said, Reason::DefaultPastLimit { value: bad.into(), limit }), "{bad}");
    }
}

/// A String keeps its text as typed, spaces and inner quotes too, and a card writes it in double
/// quotes, an inner quote escaped; a row cut short holds that many characters; one past the longest
/// is refused.
#[test]
fn a_string_is_kept_as_typed_and_written_in_double_quotes() {
    let mut shop = Shop::new();
    let p = shop.typed("String");
    assert_eq!(read(&mut shop, p, "hello"), reads(Value::String("hello".into()), "hello", "\"hello\""));
    assert_eq!(read(&mut shop, p, "  two words "), reads(Value::String("  two words ".into()), "  two words ", "\"  two words \""));
    let escaped = reads(Value::String("say \"hi\"".into()), r#"say \"hi\""#, r#""say \"hi\"""#);
    assert_eq!(read(&mut shop, p, "say \"hi\""), escaped, "typed bare, written escaped");
    assert_eq!(read(&mut shop, p, "42"), reads(Value::String("42".into()), "42", "\"42\""));
    let kept = shop.st.get(p, property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!(text_within(&shop.st, kept, 1), "4");
    assert_eq!(default_within(&shop.st, p, 1), Some("\"4\"".into()));
    let longest = "é".repeat(MAX_TEXT);
    assert_eq!(read(&mut shop, p, &longest).text, longest);
    let said = format!("the default value is longer than {MAX_TEXT} characters; a default is at most {MAX_TEXT}");
    assert_eq!(said, "the default value is longer than 1000 characters; a default is at most 1000");
    assert_eq!(refused(&shop, p, &format!("{longest}é")), (said, Reason::DefaultTooLong { max: 1000 }));
}

/// A String's inner double quote is written `\"` (UML 2.5.1, 8.2.4), as typed and on a card inside
/// its quotes, and that text reads back as the same value: one quote, two, a trailing one; every
/// other backslash is kept as it is, one before an escaped quote too; a row cut short escapes the
/// quotes it holds.
#[test]
fn a_string_s_inner_quotes_are_written_escaped_and_read_back_as_the_same_value() {
    let mut shop = Shop::new();
    let p = shop.typed("String");
    for (value, written) in [
        (r#"say "hi"#, r#"say \"hi"#),
        (r#"Don "the Don""#, r#"Don \"the Don\""#),
        (r#"6 foot 2""#, r#"6 foot 2\""#),
        (r#"""#, r#"\""#),
        (r#"C:\temp\"#, r#"C:\temp\"#),
        (r#"a\"b"#, r#"a\\"b"#),
    ] {
        let shown = format!("\"{written}\"");
        assert_eq!(read(&mut shop, p, written), reads(Value::String(value.into()), written, &shown), "{written}");
        assert_eq!(parse(&shop.st, ValueForm::String, &default_text(&shop.st, p)), Ok(Some(Value::String(value.into()))), "{written}");
    }
    assert_eq!(read(&mut shop, p, r#"Don "the Don""#).text, r#"Don \"the Don\""#, "typed bare, the same value");
    read(&mut shop, p, r#""ab"#);
    let kept = shop.st.get(p, property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!(text_within(&shop.st, kept, 1), r#"\""#);
    assert_eq!(default_within(&shop.st, p, 1), Some(r#""\"""#.into()));
}

/// An enumeration reads one of its literals whatever the case, kept as an InstanceValue and written
/// by the literal's name; another name is refused listing the literals, and an enumeration with
/// none takes no value.
#[test]
fn an_enumeration_reads_one_of_its_literals_whatever_the_case_kept_as_an_instance_value() {
    let mut shop = Shop::new();
    let colour = shop.colour;
    let p = shop.attribute(Some(colour));
    let green = archforge_uml::commands::literals(&shop.st, colour)[1];
    assert_eq!(read(&mut shop, p, "Green"), reads(Value::Literal(green), "Green", "Green"));
    assert_eq!(read(&mut shop, p, " gREEN "), reads(Value::Literal(green), "Green", "Green"));
    let kept = shop.st.get(p, property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!(shop.st.class_of(kept).unwrap(), INSTANCE_VALUE);
    assert_eq!(text_within(&shop.st, kept, 2), "Gr");
    assert_eq!(default_within(&shop.st, p, 2), Some("Gr".into()));
    let blue = "the default value \"Blue\" does not read: a default of the enumeration Colour is one of its literals: Red, Green";
    assert_eq!(refused(&shop, p, "Blue"), (blue.into(), unread("Blue", DefaultKind::Literal("Colour".into()))));
    let empty = shop.empty;
    let none = shop.attribute(Some(empty));
    let said = "the default value \"Red\" does not read: the enumeration Empty has no literals yet, so it takes no default";
    assert_eq!(refused(&shop, none, "Red"), (said.into(), unread("Red", DefaultKind::Literal("Empty".into()))));
}

/// An InstanceValue reads back as a literal only when it refers to an enumeration's literal; one
/// that refers to any other InstanceSpecification reads back as that instance (UML 2.5.1, 8.6.22),
/// one a file holds as one made here, written by the instance's name, made and kept as an
/// InstanceValue typed by the feature's type.
#[test]
fn an_instance_value_reads_as_a_literal_only_when_it_refers_to_one() {
    let mut shop = Shop::new();
    let (order, colour) = (shop.order, shop.colour);
    let o1 = shop.st.create(INSTANCE_SPECIFICATION).unwrap();
    shop.st.set(o1, named_element::NAME, MofValue::str("o1")).unwrap();
    let from_file = shop.st.create(INSTANCE_VALUE).unwrap();
    shop.st.set(from_file, instance_value::INSTANCE, MofValue::Ref(o1)).unwrap();
    assert_eq!(stored(&shop.st, from_file), Some(Value::Instance(o1)));
    let made = make(&mut shop.st, &Value::Instance(o1), Some(order)).unwrap();
    assert_eq!(shop.st.class_of(made).unwrap(), INSTANCE_VALUE);
    assert_eq!((stored(&shop.st, made), type_of(&shop.st, made)), (Some(Value::Instance(o1)), Some(order)));
    assert_eq!((text(&shop.st, made), show(&shop.st, made)), ("o1".to_string(), "o1".to_string()));
    let p = shop.attribute(Some(order));
    set_default(&mut shop.st, p, Some(&Value::Instance(o1))).unwrap();
    let kept = shop.st.get(p, property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!((stored(&shop.st, kept), type_of(&shop.st, kept)), (Some(Value::Instance(o1)), Some(order)));
    assert_eq!((default_text(&shop.st, p), default_shown(&shop.st, p)), ("o1".to_string(), Some("o1".to_string())));
    let red = archforge_uml::commands::literals(&shop.st, colour)[0];
    let literal = make(&mut shop.st, &Value::Literal(red), Some(colour)).unwrap();
    assert_eq!((stored(&shop.st, literal), type_of(&shop.st, literal)), (Some(Value::Literal(red)), Some(colour)));
}

/// A refusal lists at most twelve of an enumeration's literals, then how many more.
#[test]
fn an_enumeration_s_refusal_lists_at_most_twelve_literals_and_how_many_more() {
    let mut shop = Shop::new();
    let colour = shop.colour;
    for n in 0..13 {
        element(&mut shop.st, ENUMERATION_LITERAL, &format!("C{n}"), colour, enumeration::OWNED_LITERAL);
    }
    let p = shop.attribute(Some(colour));
    let listed = "Red, Green, C0, C1, C2, C3, C4, C5, C6, C7, C8, C9";
    let said = format!("the default value \"Blue\" does not read: a default of the enumeration Colour is one of its literals: {listed} and 3 more");
    assert_eq!(refused(&shop, p, "Blue").0, said);
}

/// A class's type, or none, keeps the text as typed as an opaque expression's body, written back
/// as it is, quotes and all; one past the longest is refused.
#[test]
fn any_other_type_or_none_keeps_the_text_as_typed_as_an_opaque_expression() {
    let mut shop = Shop::new();
    let order = shop.order;
    let by_order = shop.attribute(Some(order));
    let untyped = shop.attribute(None);
    for p in [by_order, untyped] {
        assert_eq!(read(&mut shop, p, "new Order()"), reads(Value::Opaque("new Order()".into()), "new Order()", "new Order()"));
        assert_eq!(read(&mut shop, p, " a + b "), reads(Value::Opaque(" a + b ".into()), " a + b ", " a + b "));
        assert_eq!(read(&mut shop, p, "\"quoted\""), reads(Value::Opaque("\"quoted\"".into()), "\"quoted\"", "\"quoted\""));
    }
    let kept = shop.st.get(untyped, property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    assert_eq!(shop.st.class_of(kept).unwrap(), archforge_uml::OPAQUE_EXPRESSION);
    let long = "x".repeat(MAX_TEXT + 1);
    let said = "the default value is longer than 1000 characters; a default is at most 1000";
    assert_eq!(refused(&shop, untyped, &long), (said.into(), Reason::DefaultTooLong { max: 1000 }));
}

/// A refusal names the value trimmed and cut to forty characters; the length, spaces counted, is
/// checked before the form.
#[test]
fn a_refused_value_is_named_cut_to_forty_characters_and_length_is_checked_before_form() {
    let mut shop = Shop::new();
    let p = shop.typed("Integer");
    let typed = format!("  {}  ", "a".repeat(50));
    let cut = "a".repeat(40);
    let said = format!("the default value {cut:?} does not read: an Integer's default is a whole number, such as 42 or -7");
    assert_eq!(refused(&shop, p, &typed), (said, unread(&cut, DefaultKind::Integer)));
    let too_long = format!("1{}", " ".repeat(MAX_TEXT));
    assert_eq!(refused(&shop, p, &too_long).1, Reason::DefaultTooLong { max: 1000 }, "spaces count toward the length");
    assert!(matches!(parse(&shop.st, ValueForm::Integer, &"9".repeat(MAX_TEXT + 1)), Err(ValueError::TooLong)));
}

/// A property's new default replaces its old one, whose specification goes, and none takes it away.
#[test]
fn a_new_default_replaces_the_old_and_none_takes_it_away() {
    let mut shop = Shop::new();
    let p = shop.typed("Integer");
    read(&mut shop, p, "1");
    let first = shop.st.get(p, property::DEFAULT_VALUE).unwrap().as_ref().unwrap();
    read(&mut shop, p, "2");
    assert!(!shop.st.is_alive(first), "the old specification goes");
    assert_eq!(default_text(&shop.st, p), "2");
    set_default(&mut shop.st, p, None).unwrap();
    assert_eq!(default_text(&shop.st, p), "");
    assert_eq!(default_shown(&shop.st, p), None);
}

/// Null is a value of its own, kept as a LiteralNull typed by the feature's type: it reads back as
/// null whatever form it is read again in, is written `null`, and is no text typed. The word null
/// typed is what its form reads: a String's text, an expression's body, and nothing a number reads.
#[test]
fn null_is_a_value_of_its_own_that_no_text_reads_as() {
    let mut shop = Shop::new();
    let string = shop.built_in("String");
    let null = make(&mut shop.st, &Value::Null, Some(string)).unwrap();
    assert_eq!((shop.st.class_of(null).unwrap(), type_of(&shop.st, null)), (LITERAL_NULL, Some(string)));
    assert_eq!((stored(&shop.st, null), read_only(&shop.st, null)), (Some(Value::Null), None));
    assert_eq!((text(&shop.st, null), show(&shop.st, null)), (String::new(), "null".to_string()));
    let forms = [ValueForm::Integer, ValueForm::Boolean, ValueForm::String, ValueForm::Enumeration(shop.colour), ValueForm::Opaque];
    for form in forms {
        assert_eq!(reread(&shop.st, form, null), Ok(Some(Value::Null)), "{form:?}");
    }
    assert_eq!(parse(&shop.st, ValueForm::String, "null"), Ok(Some(Value::String("null".into()))));
    assert_eq!(parse(&shop.st, ValueForm::Opaque, "null"), Ok(Some(Value::Opaque("null".into()))));
    assert!(matches!(parse(&shop.st, ValueForm::Integer, "null"), Err(ValueError::Malformed(..))));
    let typed = make(&mut shop.st, &Value::String("null".into()), Some(string)).unwrap();
    assert_eq!(show(&shop.st, typed), "\"null\"", "the String, in its quotes");
}

/// A value specification of `class` held by nothing, as a file may hold one in a slot.
fn spec(st: &mut Store, class: ClassId) -> Obj {
    st.create(class).unwrap()
}

/// The value specification that keeps `value`.
fn kept(st: &mut Store, value: Value) -> Obj {
    make(st, &value, None).unwrap()
}

/// An opaque expression with the bodies `bodies`, in the languages `languages`.
fn opaque(st: &mut Store, bodies: &[&str], languages: &[&str]) -> Obj {
    let o = spec(st, OPAQUE_EXPRESSION);
    for b in bodies {
        st.push(o, opaque_expression::BODY, MofValue::str(b)).unwrap();
    }
    for l in languages {
        st.push(o, opaque_expression::LANGUAGE, MofValue::str(l)).unwrap();
    }
    o
}

/// A value no text typed in its place keeps whole is read only, told with its metaclass and what it
/// says as UML writes it (UML 2.5.1, 8.3 and 8.4): an expression's symbol and operands, a string
/// expression's parts, every body of an opaque expression behind its language, the value inside a
/// time or duration value, an interval's two ends. A value its own text gives back whole is not.
#[test]
fn a_value_no_text_rewrites_without_loss_is_told_with_its_kind_and_what_it_says() {
    let mut shop = Shop::new();
    let colour = shop.colour;
    let st = &mut shop.st;
    let told = |st: &Store, v: Obj, kind: &str, text: &str, shown: &str| {
        assert_eq!(read_only(st, v), Some(ReadOnly { kind: kind.into(), text: text.into() }), "{kind}");
        assert_eq!(show(st, v), shown, "{kind}");
    };
    let one = kept(st, Value::Integer(1));
    let name = kept(st, Value::String("Don".into()));
    let plus = spec(st, EXPRESSION);
    told(st, plus, "Expression", "", "Expression");
    st.set(plus, expression::SYMBOL, MofValue::str("plus")).unwrap();
    told(st, plus, "Expression", "plus", "plus");
    for operand in [one, name] {
        st.push(plus, expression::OPERAND, MofValue::Ref(operand)).unwrap();
    }
    told(st, plus, "Expression", "plus(1, \"Don\")", "plus(1, \"Don\")");

    let whole = spec(st, STRING_EXPRESSION);
    for part in ["Mr ", "Don"] {
        let part = kept(st, Value::String(part.into()));
        st.push(whole, expression::OPERAND, MofValue::Ref(part)).unwrap();
    }
    told(st, whole, "StringExpression", "Mr Don", "Mr Don");
    let outer = spec(st, STRING_EXPRESSION);
    st.push(outer, string_expression::SUB_EXPRESSION, MofValue::Ref(whole)).unwrap();
    told(st, outer, "StringExpression", "Mr Don", "Mr Don");

    let several = opaque(st, &["a > 0", "a.positive()"], &["OCL", "Java"]);
    told(st, several, "OpaqueExpression", "{OCL} a > 0; {Java} a.positive()", "{OCL} a > 0; {Java} a.positive()");
    let spoken = opaque(st, &["a > 0"], &["OCL"]);
    told(st, spoken, "OpaqueExpression", "{OCL} a > 0", "{OCL} a > 0");
    let silent = opaque(st, &[], &[]);
    told(st, silent, "OpaqueExpression", "", "OpaqueExpression");
    let plain = opaque(st, &["a > 0"], &[]);
    assert_eq!((read_only(st, plain), show(st, plain)), (None, "a > 0".to_string()));

    let (day, week) = (kept(st, Value::Opaque("1 day".into())), kept(st, Value::Opaque("7 days".into())));
    let least = spec(st, DURATION);
    st.set(least, duration::EXPR, MofValue::Ref(day)).unwrap();
    told(st, least, "Duration", "1 day", "1 day");
    let most = spec(st, DURATION);
    st.set(most, duration::EXPR, MofValue::Ref(week)).unwrap();
    let lasting = spec(st, DURATION_INTERVAL);
    st.set(lasting, duration_interval::MIN, MofValue::Ref(least)).unwrap();
    st.set(lasting, duration_interval::MAX, MofValue::Ref(most)).unwrap();
    told(st, lasting, "DurationInterval", "1 day..7 days", "1 day..7 days");
    let noon = kept(st, Value::Opaque("12:00".into()));
    let at = spec(st, TIME_EXPRESSION);
    st.set(at, time_expression::EXPR, MofValue::Ref(noon)).unwrap();
    told(st, at, "TimeExpression", "12:00", "12:00");
    let between = spec(st, TIME_INTERVAL);
    st.set(between, time_interval::MIN, MofValue::Ref(at)).unwrap();
    st.set(between, time_interval::MAX, MofValue::Ref(at)).unwrap();
    told(st, between, "TimeInterval", "12:00..12:00", "12:00..12:00");
    let range = spec(st, INTERVAL);
    st.set(range, interval::MIN, MofValue::Ref(one)).unwrap();
    st.set(range, interval::MAX, MofValue::Ref(range)).unwrap();
    let shown = read_only(st, range).unwrap().text;
    assert!(shown.starts_with("1..1..") && shown.len() < 60, "an interval a file ends in itself is read no deeper than it is said: {shown}");

    let nothing = spec(st, INSTANCE_VALUE);
    told(st, nothing, "InstanceValue", "", "InstanceValue");
    let red = archforge_uml::commands::literals(st, colour)[0];
    for value in [Value::Integer(3), Value::Real(2.5), Value::Boolean(true), Value::Unlimited(None), Value::String("x".into()), Value::Literal(red)] {
        let v = kept(st, value.clone());
        assert_eq!(read_only(st, v), None, "{value:?}");
    }
}

/// A value that names an object is read only too, as no text names one: its object's name typed
/// would be that text. It is written by its object's name, or by its header when it has none.
#[test]
fn a_value_that_names_an_object_is_told_by_its_name_or_its_header() {
    let mut shop = Shop::new();
    let order = shop.order;
    let st = &mut shop.st;
    let o = st.create(INSTANCE_SPECIFICATION).unwrap();
    st.push(o, instance_specification::CLASSIFIER, MofValue::Ref(order)).unwrap();
    let v = kept(st, Value::Instance(o));
    let told = |text: &str| Some(ReadOnly { kind: "InstanceValue".into(), text: text.into() });
    assert_eq!((read_only(st, v), show(st, v)), (told(": Order"), ": Order".to_string()));
    st.set(o, named_element::NAME, MofValue::str("o1")).unwrap();
    assert_eq!((read_only(st, v), show(st, v)), (told("o1"), "o1".to_string()));
}
