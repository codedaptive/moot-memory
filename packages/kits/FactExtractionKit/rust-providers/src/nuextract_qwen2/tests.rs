use candle_core::quantized::{gguf_file, GgmlDType, QTensor};
use candle_core::{DType, Device, Tensor};

use super::embedding_table::{embedding_table, EMBEDDING_ROWS_PER_STEP};
use super::NuExtractQwen2;

/// A header whose head counts are zero or do not divide is refused with
/// a reason before any tensor is read, never a division panic.
#[test]
fn zero_or_non_dividing_head_counts_are_refused_before_any_tensor_is_read() {
    use candle_core::quantized::gguf_file::{Content, Value};
    for (heads, kv_heads, width) in [(0u32, 2u32, 896u32), (14, 0, 896), (14, 3, 896), (14, 2, 900)] {
        let metadata = [("qwen2.attention.head_count", heads), ("qwen2.attention.head_count_kv", kv_heads),
            ("qwen2.embedding_length", width), ("qwen2.context_length", 32), ("qwen2.block_count", 1)]
            .into_iter().map(|(k, v)| (k.to_string(), Value::U32(v)))
            .chain([("qwen2.attention.layer_norm_rms_epsilon".to_string(), Value::F32(1e-6))]).collect();
        let content = Content { magic: gguf_file::VersionedMagic::GgufV3, metadata,
            tensor_infos: Default::default(), tensor_data_offset: 0 };
        let error = NuExtractQwen2::from_gguf(content, &mut std::io::Cursor::new(Vec::<u8>::new()), &Device::Cpu).err()
            .unwrap_or_else(|| panic!("{heads}/{kv_heads} over {width} is refused"));
        assert_eq!(error.to_string(),
            format!("the GGUF head counts {heads}/{kv_heads} do not divide its embedding length {width}"));
    }
}

/// The widened table equals candle's own dequantize of the same F16
/// tensor, value for value, across more than one block of rows.
#[test]
fn the_embedding_table_is_candles_dequantize_in_one_tensor() {
    let rows = EMBEDDING_ROWS_PER_STEP + 37;
    let values: Vec<f32> = (0..rows * 8).map(|i| ((i % 977) as f32 - 488.0) / 64.0).collect();
    let source = Tensor::from_vec(values, (rows, 8), &Device::Cpu).unwrap().to_dtype(DType::F16).unwrap();
    let qtensor = QTensor::quantize(&source, GgmlDType::F16).unwrap();
    let path = std::env::temp_dir().join(format!("nuextract-qwen2-table-{}.gguf", uuid::Uuid::new_v4()));
    {
        let mut file = std::fs::File::create(&path).unwrap();
        gguf_file::write(&mut file, &[], &[("token_embd.weight", &qtensor)]).unwrap();
    }
    let mut file = std::fs::File::open(&path).unwrap();
    let content = gguf_file::Content::read(&mut file).unwrap();
    let ours = embedding_table(&content, &mut file, &Device::Cpu).unwrap();
    let candles = content.tensor(&mut file, "token_embd.weight", &Device::Cpu).unwrap().dequantize(&Device::Cpu).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(ours.dims(), candles.dims());
    assert_eq!(ours.flatten_all().unwrap().to_vec1::<f32>().unwrap(), candles.flatten_all().unwrap().to_vec1::<f32>().unwrap());
}

#[test]
fn the_causal_mask_hides_every_later_position() {
    let mask = NuExtractQwen2::mask(3, &Device::Cpu).unwrap().to_vec2::<u8>().unwrap();
    assert_eq!(mask, vec![vec![0, 1, 1], vec![0, 0, 1], vec![0, 0, 0]]);
}
