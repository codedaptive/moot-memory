//! Package precision from GGUF metadata, using Candle's existing header reader.
//! This reads metadata and tensor descriptors only; it never loads tensor data
//! onto a device or constructs an inference engine.

use candle_core::quantized::gguf_file;
use std::{fs::File, io::{Read, Seek}, path::Path};

pub fn inspect(path: &Path) -> Result<&'static str, String> {
    let mut file = File::open(path).map_err(|error| format!("open GGUF metadata: {error}"))?;
    inspect_reader(&mut file)
}

fn inspect_reader(reader: &mut (impl Read + Seek)) -> Result<&'static str, String> {
    let content = gguf_file::Content::read(reader)
        .map_err(|error| format!("read GGUF metadata: {error}"))?;
    let file_type = content.metadata.get("general.file_type")
        .ok_or_else(|| "unsupported GGUF precision: missing general.file_type".to_owned())?
        .to_u32().map_err(|error| format!("unsupported GGUF precision metadata: {error}"))?;
    // GGUF general.file_type is the model's declared predominant encoding,
    // not a promise that every tensor uses that encoding (norms may be F32).
    // Keep the already-shipped Q8/FP16 labels stable; distinguish all supported
    // classic/K quantization identities instead of assigning Q8 to every file.
    match file_type {
        0 => Ok("gguf-fp32"),
        1 => Ok("gguf-fp16"),
        2 => Ok("gguf-q4_0"),
        3 => Ok("gguf-q4_1"),
        4 => Ok("gguf-q4_1-fp16"),
        7 => Ok("gguf-q8"),
        8 => Ok("gguf-q5_0"),
        9 => Ok("gguf-q5_1"),
        10 => Ok("gguf-q2_k"),
        11 => Ok("gguf-q3_k_s"),
        12 => Ok("gguf-q3_k_m"),
        13 => Ok("gguf-q3_k_l"),
        14 => Ok("gguf-q4_k_s"),
        15 => Ok("gguf-q4_k_m"),
        16 => Ok("gguf-q5_k_s"),
        17 => Ok("gguf-q5_k_m"),
        18 => Ok("gguf-q6_k"),
        _ => Err(format!("unsupported GGUF general.file_type {file_type}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    // Synthetic metadata-only GGUF v3, read by the production Candle parser.
    fn header(file_type: Option<u32>) -> Vec<u8> {
        let mut bytes = b"GGUF".to_vec();
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&0u64.to_le_bytes()); // no model tensors
        bytes.extend_from_slice(&u64::from(file_type.is_some()).to_le_bytes());
        if let Some(value) = file_type {
            let key = b"general.file_type";
            bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
            bytes.extend_from_slice(key);
            bytes.extend_from_slice(&4u32.to_le_bytes()); // GGUF UINT32
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        while bytes.len() % 32 != 0 { bytes.push(0); }
        bytes
    }

    #[test]
    fn q4_q8_and_fp16_headers_have_distinct_precision_identities() {
        for (kind, expected) in [(2,"gguf-q4_0"),(7,"gguf-q8"),(1,"gguf-fp16"),
            (15,"gguf-q4_k_m"),(18,"gguf-q6_k")] {
            assert_eq!(inspect_reader(&mut Cursor::new(header(Some(kind)))).unwrap(), expected);
        }
    }

    #[test]
    fn missing_unknown_and_malformed_metadata_never_default_to_q8() {
        assert!(inspect_reader(&mut Cursor::new(header(None))).unwrap_err().contains("missing general.file_type"));
        assert!(inspect_reader(&mut Cursor::new(header(Some(u32::MAX)))).unwrap_err().contains("unsupported GGUF"));
        assert!(inspect_reader(&mut Cursor::new(b"not a GGUF".to_vec())).is_err());
    }
}
