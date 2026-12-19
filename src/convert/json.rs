//! JSON и IPYNB используют один разбор. При обычном чтении в Value
//! повторный ключ успел бы заменить первое значение ещё до проверки.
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
            "В одном объекте повторяется ключ. Укажите разные имена полей"
        } else if error.is_eof() {
            "Файл обрывается"
        } else {
            "Нарушена структура"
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
        format!("Ошибка в {format}. {detail}. Проверьте строку {row}, позицию {column}.")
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
        out.write_str("значение JSON")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            match object.entry(key) {
                Entry::Vacant(slot) => {
                    slot.insert(map.next_value_seed(&mut *self)?);
                }
                Entry::Occupied(_) => {
                    self.duplicate = true;
                    return Err(A::Error::custom("повторный ключ"));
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
