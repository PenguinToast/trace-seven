//! The save format already names every instruction. Read only the stable
//! enum tag. Stop before visiting the payload, which can contain private
//! copies, secret payments and even the caller's entire unfinished order.
use serde::{Serialize, Serializer, ser::Impossible};
use std::fmt;

pub(super) fn tag(value: &impl Serialize) -> Option<&'static str> {
    match value.serialize(Tag) {
        Ok(name) => Some(name),
        Err(Stop(name)) => name,
    }
}

struct Tag;
#[derive(Debug)]
struct Stop(Option<&'static str>);
impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Expected an instruction variant")
    }
}
impl std::error::Error for Stop {}
impl serde::ser::Error for Stop {
    fn custom<T: fmt::Display>(_: T) -> Self {
        Self(None)
    }
}

type Name = &'static str;
type Result<T = Name> = std::result::Result<T, Stop>;
type Never = Impossible<Name, Stop>;

macro_rules! unsupported {
    ($($method:ident($($arg:ty),*) $(-> $out:ty)?;)+) => {
        $(fn $method(self,$(_:$arg),*) -> Result<$($out)?>{Err(Stop(None))})+
    };
}

impl Serializer for Tag {
    type Ok = Name;
    type Error = Stop;
    type SerializeSeq = Never;
    type SerializeTuple = Never;
    type SerializeTupleStruct = Never;
    type SerializeTupleVariant = Never;
    type SerializeMap = Never;
    type SerializeStruct = Never;
    type SerializeStructVariant = Never;

    fn serialize_unit_variant(self, _: Name, _: u32, variant: Name) -> Result {
        Ok(variant)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: Name,
        _: u32,
        variant: Name,
        _: &T,
    ) -> Result {
        Ok(variant)
    }
    fn serialize_struct_variant(self, _: Name, _: u32, variant: Name, _: usize) -> Result<Never> {
        Err(Stop(Some(variant)))
    }
    fn serialize_tuple_variant(self, _: Name, _: u32, variant: Name, _: usize) -> Result<Never> {
        Err(Stop(Some(variant)))
    }
    fn serialize_some<T: ?Sized + Serialize>(self, _: &T) -> Result {
        Err(Stop(None))
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _: Name, _: &T) -> Result {
        Err(Stop(None))
    }
    unsupported! {
        serialize_bool(bool); serialize_char(char); serialize_str(&str); serialize_bytes(&[u8]);
        serialize_u8(u8); serialize_u16(u16); serialize_u32(u32); serialize_u64(u64);
        serialize_i8(i8); serialize_i16(i16); serialize_i32(i32); serialize_i64(i64);
        serialize_f32(f32); serialize_f64(f64); serialize_unit(); serialize_unit_struct(Name);
        serialize_none(); serialize_map(Option<usize>)->Never; serialize_seq(Option<usize>)->Never;
        serialize_tuple(usize)->Never; serialize_tuple_struct(Name,usize)->Never;
        serialize_struct(Name,usize)->Never;
    }
}

#[test]
fn operands_are_never_serialized() {
    struct Secret;
    impl Serialize for Secret {
        fn serialize<S: Serializer>(&self, _: S) -> std::result::Result<S::Ok, S::Error> {
            panic!("looked inside a private operand")
        }
    }
    #[derive(Serialize)]
    enum Request {
        Cancel,
        Bid(Secret),
        Pair(Secret, Secret),
        Spend { secret: Secret },
    }
    assert_eq!(tag(&Request::Cancel), Some("Cancel"));
    assert_eq!(tag(&Request::Bid(Secret)), Some("Bid"));
    assert_eq!(tag(&Request::Pair(Secret, Secret)), Some("Pair"));
    assert_eq!(tag(&Request::Spend { secret: Secret }), Some("Spend"));
}
