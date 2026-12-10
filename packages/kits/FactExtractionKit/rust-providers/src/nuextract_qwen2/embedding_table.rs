use std::io::{Read, Seek, SeekFrom};

use candle_core::quantized::{gguf_file, GgmlDType};
use candle_core::{DType, Device, Result, Tensor};

/// Rows of the embedding table widened per step of `embedding_table`: 4,096
/// rows of 896 values are 7 MiB of f16 in flight, against the 545 MiB table.
pub(super) const EMBEDDING_ROWS_PER_STEP: usize = 4096;

/// The F16 `token_embd.weight` widened to one f32 tensor on `device`. The
/// file is read a block of rows at a time and each block widened on the CPU
/// into one f32 vector, which is uploaded once: at most the f32 table on each
/// side and one block are held, never a whole f16 copy beside them. Any other
/// dtype dequantizes as candle does.
pub(super) fn embedding_table<R: Seek + Read>(ct: &gguf_file::Content, reader: &mut R, device: &Device) -> Result<Tensor> {
    let info = ct.tensor_infos.get("token_embd.weight")
        .ok_or_else(|| candle_core::Error::Msg("cannot find tensor info for token_embd.weight".into()))?;
    if info.ggml_dtype != GgmlDType::F16 {
        return ct.tensor(reader, "token_embd.weight", device)?.dequantize(device);
    }
    // The shape is candle's (vocab, hidden), as its dequantize gives it.
    let (rows, columns) = info.shape.dims2()?;
    reader.seek(SeekFrom::Start(ct.tensor_data_offset + info.offset))?;
    let mut widened: Vec<f32> = Vec::with_capacity(rows * columns);
    let mut raw = vec![0u8; EMBEDDING_ROWS_PER_STEP * columns * 2];
    let mut row = 0;
    while row < rows {
        let count = EMBEDDING_ROWS_PER_STEP.min(rows - row);
        let bytes = &mut raw[..count * columns * 2];
        reader.read_exact(bytes)?;
        let block = Tensor::from_raw_buffer(bytes, DType::F16, &[count * columns], &Device::Cpu)?.to_dtype(DType::F32)?;
        widened.extend(block.to_vec1::<f32>()?);
        row += count;
    }
    drop(raw);
    Tensor::from_vec(widened, (rows, columns), device)
}
