//! Detect duplicate keys before they can overwrite values in JSON and notebooks.
use crate::locale::Message;
use crate::locale::Topic;
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value, map::Entry};
use std::fmt;

pub(super) fn parse(input: &str, format: &str) -> super::Result<Value> {
    let mut parser = serde_json::Deserializer::from_str(input);
    let mut reader = Reader { duplicate: false };
    let result = reader
        .deserialize(&mut parser)
        .and_then(|value| parser.end().map(|()| value));
    result.map_err(|error| {
        let detail = if reader.duplicate {
            Message::new(
                "Duplicate key in one object. Give each field a unique name",
                "В одном объекте повторяется ключ. Укажите разные имена полей",
            )
            .help(Topic::Json)
        } else if error.is_eof() {
            Message::new("Unexpected end of file", "Файл обрывается").help(Topic::Json)
        } else {
            Message::new("Invalid structure", "Нарушена структура").help(Topic::Json)
        };
        let row = error.line().max(1);
        let line = input.split('\n').nth(row - 1).unwrap_or_default();
        // Serde сообщает смещение в байтах UTF-8. Если файл оборван,
        // показываем место для следующего символа после конца строки.
        let before = if error.is_eof() {
            line.len()
        } else {
            line.floor_char_boundary(error.column().saturating_sub(1))
        };
        let column = line[..before].chars().count() + 1;
        Message::new(
            format!(
                "Invalid {format}. {}. Check line {row}, column {column}.",
                detail.en
            ),
            format!(
                "Ошибка в {format}. {}. Проверьте строку {row}, позицию {column}.",
                detail.ru
            ),
        )
        .help(Topic::Json)
    })
}

struct Reader {
    duplicate: bool,
}

// Вложенные объекты и элементы массивов проходят через тот же обработчик.
impl<'de> DeserializeSeed<'de> for &mut Reader {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for &mut Reader {
    type Value = Value;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a JSON value")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            // Так serde_json передаёт число, сохраняя его цифры. Обычный объект
            // с таким же ключом отличается видом значения.
            if object.is_empty() && key == NUMBER {
                match map.next_value_seed(NumberText(&mut *self))? {
                    Scalar::Number(digits) => {
                        return digits
                            .parse::<serde_json::Number>()
                            .map(Value::Number)
                            .map_err(A::Error::custom);
                    }
                    Scalar::Other(value) => {
                        object.insert(key, value);
                        continue;
                    }
                }
            }
            match object.entry(key) {
                Entry::Vacant(slot) => {
                    slot.insert(map.next_value_seed(&mut *self)?);
                }
                Entry::Occupied(_) => {
                    self.duplicate = true;
                    return Err(A::Error::custom("duplicate key"));
                }
            }
        }
        Ok(Value::Object(object))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut array = Vec::new();
        while let Some(value) = seq.next_element_seed(&mut *self)? {
            array.push(value);
        }
        Ok(Value::Array(array))
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }
}

const NUMBER: &str = "$serde_json::private::Number";

enum Scalar {
    Number(String),
    Other(Value),
}

struct NumberText<'a>(&'a mut Reader);

impl<'de> DeserializeSeed<'de> for NumberText<'_> {
    type Value = Scalar;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Scalar, D::Error> {
        deserializer.deserialize_any(self)
    }
}

// Число приходит готовой строкой, строка JSON – заимствованным текстом.
impl<'de> Visitor<'de> for NumberText<'_> {
    type Value = Scalar;

    fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a JSON value")
    }

    fn visit_string<E>(self, value: String) -> Result<Scalar, E> {
        Ok(Scalar::Number(value))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Scalar, A::Error> {
        self.0.visit_map(map).map(Scalar::Other)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Scalar, A::Error> {
        self.0.visit_seq(seq).map(Scalar::Other)
    }

    fn visit_unit<E>(self) -> Result<Scalar, E> {
        Ok(Scalar::Other(Value::Null))
    }

    fn visit_bool<E>(self, value: bool) -> Result<Scalar, E> {
        Ok(Scalar::Other(value.into()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Scalar, E> {
        Ok(Scalar::Other(value.into()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Scalar, E> {
        Ok(Scalar::Other(value.into()))
    }

    fn visit_str<E>(self, value: &str) -> Result<Scalar, E> {
        Ok(Scalar::Other(value.into()))
    }
}
