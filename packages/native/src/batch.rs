//! Atomic decoder for the React mutation batch.
//!
//! The JS reconciler queues DOM-like operations during React's commit and sends
//! one JSON array through napi. Every tuple is parsed before any mutation is
//! applied, so malformed input cannot leave JS and Rust with different trees.

use napi::{Error, Result};

use crate::{retained_tree::RetainedTree, style::StyleDesc};

#[derive(Debug)]
enum BatchOp {
    CreateElement {
        id: u64,
        element_type: String,
    },
    DestroyElement {
        id: u64,
    },
    AppendChild {
        parent_id: u64,
        child_id: u64,
    },
    RemoveChild {
        parent_id: u64,
        child_id: u64,
    },
    InsertBefore {
        parent_id: u64,
        child_id: u64,
        before_id: u64,
    },
    SetStyle {
        id: u64,
        style: Box<StyleDesc>,
    },
    SetText {
        id: u64,
        content: String,
    },
    SetEventListener {
        id: u64,
        event_type: String,
        has_handler: bool,
    },
    SetRoot {
        id: u64,
    },
    SetCustomProp {
        id: u64,
        key: String,
        value: serde_json::Value,
    },
}

pub(crate) fn apply_batch_to_tree(tree: &mut RetainedTree, json: &str) -> Result<Vec<f64>> {
    let raw: Vec<serde_json::Value> = serde_json::from_str(json)
        .map_err(|error| Error::from_reason(format!("failed to parse mutation batch: {error}")))?;
    let parsed = parse_ops(&raw)?;
    let mut destroyed = Vec::new();

    for op in parsed {
        match op {
            BatchOp::CreateElement { id, element_type } => tree.create_element(id, element_type),
            BatchOp::DestroyElement { id } => destroyed.extend(
                tree.destroy_element(id)
                    .into_iter()
                    .map(|value| value as f64),
            ),
            BatchOp::AppendChild {
                parent_id,
                child_id,
            } => tree.append_child(parent_id, child_id),
            BatchOp::RemoveChild {
                parent_id,
                child_id,
            } => tree.remove_child(parent_id, child_id),
            BatchOp::InsertBefore {
                parent_id,
                child_id,
                before_id,
            } => tree.insert_before(parent_id, child_id, before_id),
            BatchOp::SetStyle { id, style } => tree.set_style(id, *style),
            BatchOp::SetText { id, content } => tree.set_text(id, content),
            BatchOp::SetEventListener {
                id,
                event_type,
                has_handler,
            } => tree.set_event_listener(id, event_type, has_handler),
            BatchOp::SetRoot { id } => tree.set_root(id),
            BatchOp::SetCustomProp { id, key, value } => tree.set_custom_prop(id, key, value),
        }
    }
    Ok(destroyed)
}

fn parse_ops(raw: &[serde_json::Value]) -> Result<Vec<BatchOp>> {
    raw.iter()
        .enumerate()
        .map(|(index, value)| parse_op(index, value))
        .collect()
}

fn parse_op(index: usize, value: &serde_json::Value) -> Result<BatchOp> {
    let tuple = value
        .as_array()
        .ok_or_else(|| invalid(index, "operation must be an array"))?;
    let name = string(tuple, 0, index)?;
    match name.as_str() {
        "createElement" => Ok(BatchOp::CreateElement {
            id: id(tuple, 1, index)?,
            element_type: string(tuple, 2, index)?,
        }),
        "destroyElement" => Ok(BatchOp::DestroyElement {
            id: id(tuple, 1, index)?,
        }),
        "appendChild" => Ok(BatchOp::AppendChild {
            parent_id: id(tuple, 1, index)?,
            child_id: id(tuple, 2, index)?,
        }),
        "removeChild" => Ok(BatchOp::RemoveChild {
            parent_id: id(tuple, 1, index)?,
            child_id: id(tuple, 2, index)?,
        }),
        "insertBefore" => Ok(BatchOp::InsertBefore {
            parent_id: id(tuple, 1, index)?,
            child_id: id(tuple, 2, index)?,
            before_id: id(tuple, 3, index)?,
        }),
        "setStyle" => Ok(BatchOp::SetStyle {
            id: id(tuple, 1, index)?,
            style: decode(tuple, 2, index)?,
        }),
        "setText" => Ok(BatchOp::SetText {
            id: id(tuple, 1, index)?,
            content: string(tuple, 2, index)?,
        }),
        "setEventListener" => Ok(BatchOp::SetEventListener {
            id: id(tuple, 1, index)?,
            event_type: string(tuple, 2, index)?,
            has_handler: boolean(tuple, 3, index)?,
        }),
        "setRoot" => Ok(BatchOp::SetRoot {
            id: id(tuple, 1, index)?,
        }),
        "setCustomProp" | "setCustomPropValue" => Ok(BatchOp::SetCustomProp {
            id: id(tuple, 1, index)?,
            key: string(tuple, 2, index)?,
            value: payload(tuple, 3, index)?,
        }),
        other => Err(invalid(index, &format!("unknown opcode {other:?}"))),
    }
}

fn id(tuple: &[serde_json::Value], position: usize, op: usize) -> Result<u64> {
    let number = tuple
        .get(position)
        .and_then(serde_json::Value::as_f64)
        .ok_or_else(|| invalid(op, &format!("missing numeric id at index {position}")))?;
    if !number.is_finite() || number < 0.0 || number.fract() != 0.0 || number > (1_u64 << 53) as f64
    {
        return Err(invalid(op, &format!("invalid element id {number}")));
    }
    Ok(number as u64)
}

fn string(tuple: &[serde_json::Value], position: usize, op: usize) -> Result<String> {
    tuple
        .get(position)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| invalid(op, &format!("missing string at index {position}")))
}

fn boolean(tuple: &[serde_json::Value], position: usize, op: usize) -> Result<bool> {
    tuple
        .get(position)
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| invalid(op, &format!("missing boolean at index {position}")))
}

fn payload(tuple: &[serde_json::Value], position: usize, op: usize) -> Result<serde_json::Value> {
    let value = tuple
        .get(position)
        .ok_or_else(|| invalid(op, &format!("missing value at index {position}")))?;
    if let Some(encoded) = value.as_str() {
        // Direct napi calls historically stringified payloads. A literal string
        // that is not JSON remains a string instead of making the whole batch fail.
        Ok(serde_json::from_str(encoded).unwrap_or_else(|_| value.clone()))
    } else {
        Ok(value.clone())
    }
}

fn decode<T: serde::de::DeserializeOwned>(
    tuple: &[serde_json::Value],
    position: usize,
    op: usize,
) -> Result<T> {
    serde_json::from_value(payload(tuple, position, op)?)
        .map_err(|error| invalid(op, &format!("invalid payload: {error}")))
}

fn invalid(index: usize, reason: &str) -> Error {
    Error::from_reason(format!("mutation batch op {index}: {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_the_dom_like_protocol() {
        let mut tree = RetainedTree::new();
        let destroyed = apply_batch_to_tree(
            &mut tree,
            r##"[
                ["createElement",1,"div"],
                ["createElement",2,"text"],
                ["setStyle",1,{"flexDirection":"column","borderColor":"#fff"}],
                ["setText",2,"hello"],
                ["appendChild",1,2],
                ["setEventListener",2,"click",true],
                ["setCustomPropValue",2,"testId","greeting"],
                ["setRoot",1]
            ]"##,
        )
        .unwrap();
        assert!(destroyed.is_empty());
        assert_eq!(tree.root_id, Some(1));
        assert_eq!(tree.all_text(), vec!["hello"]);
        assert!(tree.get(2).unwrap().has_event("click"));
        assert_eq!(tree.find_by_test_id("greeting"), Some(2));
    }

    #[test]
    fn returns_every_destroyed_descendant() {
        let mut tree = RetainedTree::new();
        apply_batch_to_tree(
            &mut tree,
            r#"[["createElement",1,"div"],["createElement",2,"text"],["appendChild",1,2],["setRoot",1]]"#,
        )
        .unwrap();
        let mut destroyed = apply_batch_to_tree(&mut tree, r#"[["destroyElement",1]]"#).unwrap();
        destroyed.sort_by(f64::total_cmp);
        assert_eq!(destroyed, vec![1.0, 2.0]);
    }

    #[test]
    fn parsing_is_atomic() {
        let mut tree = RetainedTree::new();
        let revision = tree.revision();
        let error = apply_batch_to_tree(
            &mut tree,
            r#"[["createElement",1,"div"],["notARealOpcode",2]]"#,
        )
        .unwrap_err();
        assert!(error.to_string().contains("unknown opcode"));
        assert!(tree.elements.is_empty());
        assert_eq!(tree.revision(), revision);
    }

    #[test]
    fn rejects_fractional_and_unsafe_js_ids() {
        let mut tree = RetainedTree::new();
        assert!(apply_batch_to_tree(&mut tree, r#"[["createElement",1.5,"div"]]"#).is_err());
        assert!(
            apply_batch_to_tree(&mut tree, r#"[["createElement",9007199254740994,"div"]]"#)
                .is_err()
        );
    }
}
