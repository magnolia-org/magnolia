//! turns what mpv hands over into json values.

use serde_json::Value;
use std::ffi::{c_char, c_int, CStr};

use super::ffi::{
    MpvEventProperty, MpvNode, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG, MPV_FORMAT_INT64, MPV_FORMAT_NODE,
    MPV_FORMAT_NODE_ARRAY, MPV_FORMAT_NODE_MAP, MPV_FORMAT_STRING,
};

/// null when mpv has no value right now.
///
/// # Safety
/// `property` has to come from the event mpv returned last.
pub unsafe fn read_property(property: &MpvEventProperty) -> Value {
    if property.data.is_null() {
        return Value::Null;
    }
    match property.format {
        MPV_FORMAT_FLAG => Value::from(*property.data.cast::<c_int>() != 0),
        MPV_FORMAT_INT64 => Value::from(*property.data.cast::<i64>()),
        MPV_FORMAT_DOUBLE => Value::from(*property.data.cast::<f64>()),
        MPV_FORMAT_NODE => read_node(&*property.data.cast::<MpvNode>()),
        _ => Value::Null,
    }
}

unsafe fn read_node(node: &MpvNode) -> Value {
    match node.format {
        MPV_FORMAT_STRING => Value::from(read_text(node.value.string)),
        MPV_FORMAT_FLAG => Value::from(node.value.flag != 0),
        MPV_FORMAT_INT64 => Value::from(node.value.int64),
        MPV_FORMAT_DOUBLE => Value::from(node.value.double),
        MPV_FORMAT_NODE_ARRAY | MPV_FORMAT_NODE_MAP if !node.value.list.is_null() => {
            let list = &*node.value.list;
            let entries = (0..usize::try_from(list.count).unwrap_or(0)).map(|index| {
                let value = read_node(&*list.values.add(index));
                (index, value)
            });
            if node.format == MPV_FORMAT_NODE_ARRAY {
                entries.map(|(_, value)| value).collect()
            } else {
                entries.map(|(index, value)| (read_text(*list.keys.add(index)), value)).collect()
            }
        }
        _ => Value::Null,
    }
}

/// # Safety
/// `text` has to be null or a c string.
pub unsafe fn read_text(text: *const c_char) -> String {
    if text.is_null() {
        String::new()
    } else {
        CStr::from_ptr(text).to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::super::ffi::{MpvNodeList, MpvNodeValue};
    use super::*;
    use serde_json::json;

    #[test]
    fn nested_nodes_become_json() {
        let node = |value, format| MpvNode { value, format };
        let entries = [
            node(MpvNodeValue { string: c"Opening".as_ptr() }, MPV_FORMAT_STRING),
            node(MpvNodeValue { double: 1.5 }, MPV_FORMAT_DOUBLE),
            node(MpvNodeValue { int64: 9 }, 42),
        ];
        let keys = [c"title".as_ptr(), c"time".as_ptr(), c"new".as_ptr()];
        let map = MpvNodeList { count: 3, values: entries.as_ptr(), keys: keys.as_ptr() };
        let chapter = node(MpvNodeValue { list: &map }, MPV_FORMAT_NODE_MAP);
        let array = MpvNodeList { count: 1, values: &chapter, keys: std::ptr::null() };
        let chapters = node(MpvNodeValue { list: &array }, MPV_FORMAT_NODE_ARRAY);

        let value = unsafe { read_node(&chapters) };
        assert_eq!(value, json!([{ "title": "Opening", "time": 1.5, "new": null }]));
    }
}
