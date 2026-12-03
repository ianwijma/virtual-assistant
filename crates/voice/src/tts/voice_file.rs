//! Changing a voice file so that it also outputs its durations.
//!
//! A voice file is an ONNX model. The durations are an inner value of the
//! model's graph (Piper: `/Ceil_output_0`). We make that value a graph output
//! by editing the protobuf bytes directly: `ModelProto` field 7 is the graph,
//! and in `GraphProto` field 12 is the repeated outputs and field 13 the
//! repeated inner value descriptions.

use heem_core::ports::PortError;

const MODEL_GRAPH: u64 = 7;
const GRAPH_OUTPUT: u64 = 12;
const GRAPH_VALUE_INFO: u64 = 13;
const VALUE_INFO_NAME: u64 = 1;
const VALUE_INFO_TYPE: u64 = 2;
/// ONNX `TensorProto.DataType.FLOAT`, used when the file has no description of
/// the inner value.
const ELEMENT_TYPE_FLOAT: u64 = 1;

/// The model bytes with the inner value `value_name` added to the graph's
/// outputs. When the model already outputs it, the bytes come back unchanged.
pub fn expose_inner_output(model: &[u8], value_name: &str) -> Result<Vec<u8>, PortError> {
    let bad = || PortError::other("the voice file is not a valid ONNX model");
    let mut model_fields = split_fields(model).ok_or_else(bad)?;
    let graph_index = model_fields
        .iter()
        .position(|field| field.number == MODEL_GRAPH && field.wire_type == 2)
        .ok_or_else(bad)?;
    let mut graph_fields = split_fields(model_fields[graph_index].payload).ok_or_else(bad)?;

    let named = |field: &Field<'_>, number: u64| {
        field.number == number
            && field.wire_type == 2
            && split_fields(field.payload).is_some_and(|inner| {
                inner.iter().any(|entry| {
                    entry.number == VALUE_INFO_NAME && entry.payload == value_name.as_bytes()
                })
            })
    };
    if graph_fields.iter().any(|field| named(field, GRAPH_OUTPUT)) {
        return Ok(model.to_vec());
    }
    let described = graph_fields
        .iter()
        .find(|field| named(field, GRAPH_VALUE_INFO))
        .map(|field| field.payload.to_vec());
    let new_output = described.unwrap_or_else(|| float_value_info(value_name));

    // The new output goes after the last existing one.
    let insert_at = graph_fields
        .iter()
        .rposition(|field| field.number == GRAPH_OUTPUT)
        .map_or(graph_fields.len(), |position| position + 1);
    graph_fields.insert(
        insert_at,
        Field {
            number: GRAPH_OUTPUT,
            wire_type: 2,
            payload: &new_output,
        },
    );
    let graph_bytes = join_fields(&graph_fields);
    model_fields[graph_index].payload = &graph_bytes;
    Ok(join_fields(&model_fields))
}

/// A `ValueInfoProto` that says "a float tensor of unknown shape".
fn float_value_info(name: &str) -> Vec<u8> {
    // TypeProto.tensor_type (1) { elem_type (1) }
    let mut tensor = Vec::new();
    write_varint(&mut tensor, 1 << 3);
    write_varint(&mut tensor, ELEMENT_TYPE_FLOAT);
    let mut type_proto = Vec::new();
    write_field(&mut type_proto, 1, &tensor);
    let mut value_info = Vec::new();
    write_field(&mut value_info, VALUE_INFO_NAME, name.as_bytes());
    write_field(&mut value_info, VALUE_INFO_TYPE, &type_proto);
    value_info
}

/// One field of a protobuf message. Only the length delimited ones have their
/// payload edited; the others keep their raw bytes (tag included) as payload.
struct Field<'a> {
    number: u64,
    wire_type: u64,
    payload: &'a [u8],
}

/// The fields of a message in order. Fields that are not length delimited keep
/// their value bytes as they are. `None` when the bytes are not a message.
fn split_fields(message: &[u8]) -> Option<Vec<Field<'_>>> {
    let mut fields = Vec::new();
    let mut position = 0;
    while position < message.len() {
        let (tag, tag_size) = read_varint(&message[position..])?;
        position += tag_size;
        let (number, wire_type) = (tag >> 3, tag & 7);
        let rest = &message[position..];
        let payload_size = match wire_type {
            0 => read_varint(rest)?.1,
            1 => 8,
            5 => 4,
            2 => {
                let (length, length_size) = read_varint(rest)?;
                let length = usize::try_from(length).ok()?;
                position += length_size;
                let payload = message.get(position..position.checked_add(length)?)?;
                position += length;
                fields.push(Field {
                    number,
                    wire_type,
                    payload,
                });
                continue;
            }
            _ => return None,
        };
        let payload = message.get(position..position.checked_add(payload_size)?)?;
        position += payload_size;
        fields.push(Field {
            number,
            wire_type,
            payload,
        });
    }
    Some(fields)
}

fn join_fields(fields: &[Field<'_>]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in fields {
        write_varint(&mut bytes, (field.number << 3) | field.wire_type);
        if field.wire_type == 2 {
            write_varint(&mut bytes, field.payload.len() as u64);
        }
        bytes.extend_from_slice(field.payload);
    }
    bytes
}

fn write_field(bytes: &mut Vec<u8>, number: u64, payload: &[u8]) {
    write_varint(bytes, (number << 3) | 2);
    write_varint(bytes, payload.len() as u64);
    bytes.extend_from_slice(payload);
}

fn read_varint(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0u64;
    for (index, &byte) in bytes.iter().enumerate().take(10) {
        value |= u64::from(byte & 0x7f) << (7 * index);
        if byte & 0x80 == 0 {
            return Some((value, index + 1));
        }
    }
    None
}

fn write_varint(bytes: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        bytes.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph_outputs(model: &[u8]) -> Vec<Vec<u8>> {
        let model_fields = split_fields(model).unwrap();
        let graph = model_fields
            .iter()
            .find(|field| field.number == MODEL_GRAPH)
            .unwrap();
        split_fields(graph.payload)
            .unwrap()
            .into_iter()
            .filter(|field| field.number == GRAPH_OUTPUT)
            .map(|field| field.payload.to_vec())
            .collect()
    }

    fn tiny_model(with_description: bool) -> Vec<u8> {
        let mut graph = Vec::new();
        write_field(&mut graph, 1, b"a node");
        write_field(&mut graph, GRAPH_OUTPUT, &float_value_info("audio"));
        if with_description {
            write_field(&mut graph, GRAPH_VALUE_INFO, &float_value_info("inner"));
        }
        let mut model = Vec::new();
        write_varint(&mut model, 1 << 3);
        write_varint(&mut model, 8);
        write_field(&mut model, MODEL_GRAPH, &graph);
        write_field(&mut model, 14, b"keeps its place");
        model
    }

    #[test]
    fn an_inner_value_becomes_an_output() {
        for with_description in [true, false] {
            let changed = expose_inner_output(&tiny_model(with_description), "inner").unwrap();
            let outputs = graph_outputs(&changed);
            assert_eq!(outputs.len(), 2);
            assert_eq!(outputs[1], float_value_info("inner"));
            // Nothing else moved: the rest of the model is as it was.
            let fields = split_fields(&changed).unwrap();
            assert_eq!(fields.last().unwrap().payload, b"keeps its place");
        }
    }

    #[test]
    fn an_existing_output_stays_as_it_is() {
        let model = tiny_model(false);
        assert_eq!(expose_inner_output(&model, "audio").unwrap(), model);
    }
}
