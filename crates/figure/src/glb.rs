//! Just enough of a glb (binary glTF) reader: its JSON, its binary chunk, the node
//! tree with world matrices, and float accessors.

use serde_json::Value;

use crate::error::FigureError;
use crate::math::{MAT4_IDENTITY, Mat4, QUAT_IDENTITY, mat4_compose, mat4_multiply};

const MAGIC: u32 = 0x4654_6C67;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BINARY: u32 = 0x004E_4942;
const COMPONENT_FLOAT: u64 = 5126;

/// A parsed glb file.
pub struct Glb {
    file: String,
    /// The glTF JSON.
    pub json: Value,
    binary: Vec<u8>,
}

/// The world matrix of every node, and each node's parent.
pub struct NodeWorlds {
    /// The world matrix of node `i`.
    pub world: Vec<Mat4>,
    /// The parent of node `i`, if it has one.
    pub parent: Vec<Option<usize>>,
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

impl Glb {
    /// Reads a glb. `file` is the name used in error messages.
    pub fn parse(file: &str, bytes: &[u8]) -> Result<Self, FigureError> {
        let problem = |text: &str| FigureError::Glb {
            file: file.to_string(),
            problem: text.to_string(),
        };
        if read_u32(bytes, 0) != Some(MAGIC) {
            return Err(problem("it is not a glb file"));
        }
        if read_u32(bytes, 4) != Some(2) {
            return Err(problem("only glTF version 2 is read"));
        }
        let total = read_u32(bytes, 8).ok_or_else(|| problem("it is cut short"))? as usize;
        let end = total.min(bytes.len());
        let mut json = None;
        let mut binary = Vec::new();
        let mut at = 12;
        while at + 8 <= end {
            let length = read_u32(bytes, at).ok_or_else(|| problem("it is cut short"))? as usize;
            let kind = read_u32(bytes, at + 4).ok_or_else(|| problem("it is cut short"))?;
            let body = bytes
                .get(at + 8..at + 8 + length)
                .ok_or_else(|| problem("a chunk is cut short"))?;
            match kind {
                CHUNK_JSON => {
                    json = Some(
                        serde_json::from_slice::<Value>(body)
                            .map_err(|error| problem(&format!("its JSON is invalid: {error}")))?,
                    );
                }
                CHUNK_BINARY if binary.is_empty() => binary = body.to_vec(),
                _ => {}
            }
            at += 8 + length.div_ceil(4) * 4;
        }
        let json = json.ok_or_else(|| problem("it has no JSON chunk"))?;
        Ok(Self {
            file: file.to_string(),
            json,
            binary,
        })
    }

    /// An error about this file.
    pub fn problem(&self, text: impl Into<String>) -> FigureError {
        FigureError::Glb {
            file: self.file.clone(),
            problem: text.into(),
        }
    }

    /// The world matrices of every node.
    pub fn node_worlds(&self) -> Result<NodeWorlds, FigureError> {
        let nodes = self
            .json
            .get("nodes")
            .and_then(Value::as_array)
            .ok_or_else(|| self.problem("it has no nodes"))?;
        let mut parent = vec![None; nodes.len()];
        for (index, node) in nodes.iter().enumerate() {
            for child in node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let child = child
                    .as_u64()
                    .map(|child| child as usize)
                    .filter(|child| *child < nodes.len())
                    .ok_or_else(|| self.problem("a node names a child that does not exist"))?;
                parent[child] = Some(index);
            }
        }
        let mut world: Vec<Option<Mat4>> = vec![None; nodes.len()];
        for index in 0..nodes.len() {
            self.fill_world(nodes, &parent, &mut world, index)?;
        }
        Ok(NodeWorlds {
            world: world
                .into_iter()
                .map(|matrix| matrix.unwrap_or(MAT4_IDENTITY))
                .collect(),
            parent,
        })
    }

    fn fill_world(
        &self,
        nodes: &[Value],
        parent: &[Option<usize>],
        world: &mut [Option<Mat4>],
        index: usize,
    ) -> Result<(), FigureError> {
        // Walk up to a node that is done or a root, then fill the chain back down.
        // No recursion, so a long chain cannot exhaust the stack.
        let mut chain = Vec::new();
        let mut on_chain = vec![false; nodes.len()];
        let mut current = Some(index);
        while let Some(at) = current {
            if world[at].is_some() {
                break;
            }
            if on_chain[at] {
                return Err(self.problem("its node tree loops"));
            }
            on_chain[at] = true;
            chain.push(at);
            current = parent[at];
        }
        for at in chain.into_iter().rev() {
            let local = self.local_matrix(&nodes[at])?;
            world[at] = Some(match parent[at] {
                Some(parent_index) => {
                    mat4_multiply(&world[parent_index].unwrap_or(MAT4_IDENTITY), &local)
                }
                None => local,
            });
        }
        Ok(())
    }

    pub(crate) fn local_matrix(&self, node: &Value) -> Result<Mat4, FigureError> {
        if let Some(values) = node.get("matrix") {
            let numbers = numbers(values, 16)
                .ok_or_else(|| self.problem("a node matrix is not 16 numbers"))?;
            let mut matrix = [0.0; 16];
            matrix.copy_from_slice(&numbers);
            return Ok(matrix);
        }
        let translation = match node.get("translation") {
            Some(values) => numbers(values, 3)
                .ok_or_else(|| self.problem("a node translation is not 3 numbers"))?,
            None => vec![0.0; 3],
        };
        let rotation = match node.get("rotation") {
            Some(values) => numbers(values, 4)
                .ok_or_else(|| self.problem("a node rotation is not 4 numbers"))?,
            None => QUAT_IDENTITY.to_vec(),
        };
        let scale = match node.get("scale") {
            Some(values) => {
                numbers(values, 3).ok_or_else(|| self.problem("a node scale is not 3 numbers"))?
            }
            None => vec![1.0; 3],
        };
        Ok(mat4_compose(
            [translation[0], translation[1], translation[2]],
            [rotation[0], rotation[1], rotation[2], rotation[3]],
            [scale[0], scale[1], scale[2]],
        ))
    }

    /// Reads a float accessor as a flat list, with its number of components per element.
    pub fn read_float_accessor(
        &self,
        accessor_index: usize,
    ) -> Result<(Vec<f64>, usize), FigureError> {
        let accessor = self
            .json
            .get("accessors")
            .and_then(|accessors| accessors.get(accessor_index))
            .ok_or_else(|| self.problem(format!("accessor {accessor_index} does not exist")))?;
        if accessor.get("componentType").and_then(Value::as_u64) != Some(COMPONENT_FLOAT) {
            return Err(self.problem("an animation accessor is not float"));
        }
        let components = match accessor.get("type").and_then(Value::as_str) {
            Some("SCALAR") => 1,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            _ => return Err(self.problem("an animation accessor has an unexpected type")),
        };
        let count = accessor.get("count").and_then(Value::as_u64).unwrap_or(0) as usize;
        let view_index = accessor
            .get("bufferView")
            .and_then(Value::as_u64)
            .ok_or_else(|| self.problem("an animation accessor has no buffer view"))?
            as usize;
        let view = self
            .json
            .get("bufferViews")
            .and_then(|views| views.get(view_index))
            .ok_or_else(|| self.problem(format!("buffer view {view_index} does not exist")))?;
        let view_offset = view.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let accessor_offset = accessor
            .get("byteOffset")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let element_size = components * 4;
        let stride = view
            .get("byteStride")
            .and_then(Value::as_u64)
            .map_or(element_size, |stride| stride as usize);
        let past_end = || self.problem("an accessor reads past the binary chunk");
        if stride < element_size {
            return Err(self.problem("a buffer view's stride is smaller than its elements"));
        }
        let start = view_offset
            .checked_add(accessor_offset)
            .ok_or_else(past_end)?;
        // Check the whole byte range against the buffer before allocating from `count`.
        if count > 0 {
            let end = (count - 1)
                .checked_mul(stride)
                .and_then(|span| span.checked_add(start))
                .and_then(|last| last.checked_add(element_size))
                .ok_or_else(past_end)?;
            let view_end = match view.get("byteLength").and_then(Value::as_u64) {
                Some(length) => view_offset.saturating_add(length as usize),
                None => self.binary.len(),
            };
            if end > self.binary.len().min(view_end) {
                return Err(past_end());
            }
        }
        let mut values = Vec::with_capacity(count * components);
        for element in 0..count {
            for component in 0..components {
                let at = start + element * stride + component * 4;
                let slice = self.binary.get(at..at + 4).ok_or_else(past_end)?;
                values.push(f64::from(f32::from_le_bytes([
                    slice[0], slice[1], slice[2], slice[3],
                ])));
            }
        }
        Ok((values, components))
    }
}

fn numbers(values: &Value, expected: usize) -> Option<Vec<f64>> {
    let list = values.as_array()?;
    if list.len() != expected {
        return None;
    }
    list.iter().map(Value::as_f64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glb(json: &str, binary: &[u8]) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let total = 12 + 8 + json.len() + 8 + binary.len();
        let mut bytes = Vec::new();
        bytes.extend(MAGIC.to_le_bytes());
        bytes.extend(2u32.to_le_bytes());
        bytes.extend((total as u32).to_le_bytes());
        bytes.extend((json.len() as u32).to_le_bytes());
        bytes.extend(CHUNK_JSON.to_le_bytes());
        bytes.extend(json);
        bytes.extend((binary.len() as u32).to_le_bytes());
        bytes.extend(CHUNK_BINARY.to_le_bytes());
        bytes.extend(binary);
        bytes
    }

    #[test]
    fn an_accessor_longer_than_the_binary_is_an_error() {
        let json = r#"{"accessors":[{"componentType":5126,"type":"VEC4","count":4000000000,"bufferView":0}],
            "bufferViews":[{"buffer":0}]}"#;
        let file = Glb::parse("x.glb", &glb(json, &[0; 16])).unwrap();
        assert!(file.read_float_accessor(0).is_err());
    }

    #[test]
    fn a_zero_stride_with_a_huge_count_is_an_error() {
        let json = r#"{"accessors":[{"componentType":5126,"type":"VEC4","count":4000000000,"bufferView":0}],
            "bufferViews":[{"buffer":0,"byteStride":0}]}"#;
        let file = Glb::parse("x.glb", &glb(json, &[0; 16])).unwrap();
        assert!(file.read_float_accessor(0).is_err());
    }

    #[test]
    fn a_node_loop_is_an_error() {
        let json = r#"{"nodes":[{"children":[1]},{"children":[0]}]}"#;
        let file = Glb::parse("x.glb", &glb(json, &[0; 4])).unwrap();
        assert!(file.node_worlds().is_err());
    }
}
