use super::errors::{failed, invalid};
use candle_core::quantized::{GgmlDType, QTensor};
use candle_core::{Device, Tensor};
use fact_extraction_kit::FactExtractionError;

/// Q4_0: 32 weights per block, an f16 scale then 16 bytes of 4-bit codes.
const Q4_0_BLOCK: usize = 32;
const Q4_0_BLOCK_BYTES: usize = 18;

/// An f16 bit pattern as f32 (IEEE 754 half), for the Q4_0 block scales of
/// the rows read straight from the GGUF.
pub(super) fn f16_bits_to_f32(h: u16) -> f32 {
    let sign = ((h >> 15) as u32) << 31;
    let exponent = ((h >> 10) & 0x1f) as u32;
    let mantissa = (h & 0x3ff) as u32;
    let bits = match (exponent, mantissa) {
        (0, 0) => sign,
        (0, mut m) => {
            // Subnormal: shift the mantissa up to an implicit 1 and lower the exponent to match.
            let mut e: u32 = 127 - 15 + 1;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((m & 0x3ff) << 13)
        }
        (31, m) => sign | 0x7f80_0000 | (m << 13),
        (e, m) => sign | ((e + 127 - 15) << 23) | (m << 13),
    };
    f32::from_bits(bits)
}

/// The token embedding as Q4_0 bytes, dequantized one row at a time: the table
/// is 151,669 × 2,048, so a full f32 copy would cost 1.2 GB for the few rows a
/// call reads. Rows are exact (t · s16 with s16 an f16 scale).
pub(super) struct QuantizedRows {
    pub(super) bytes: Vec<u8>,
    pub(super) rows: usize,
    pub(super) cols: usize,
}

impl QuantizedRows {
    pub(super) fn new(table: &QTensor) -> Result<Self, FactExtractionError> {
        if table.dtype() != GgmlDType::Q4_0 {
            return Err(invalid("token_embd is not Q4_0"));
        }
        let (rows, cols) = table.shape().dims2().map_err(|_| invalid("token_embd is not a matrix"))?;
        if cols % Q4_0_BLOCK != 0 {
            return Err(invalid("token_embd width is not a multiple of 32"));
        }
        let expected = rows.checked_mul(Q4_0_BLOCK_BYTES).and_then(|n| n.checked_mul(cols / Q4_0_BLOCK));
        let bytes = table.data().map_err(failed)?.into_owned();
        if expected != Some(bytes.len()) {
            return Err(invalid("token_embd size does not match its shape"));
        }
        Ok(Self { bytes, rows, cols })
    }

    /// Row `id` as f32: per 32-block, low nibbles then high nibbles, (q − 8) · d.
    pub(super) fn row(&self, id: u32) -> Result<Vec<f32>, FactExtractionError> {
        let id = id as usize;
        if id >= self.rows {
            return Err(failed(format!("token id {id} is outside the vocabulary")));
        }
        let row_bytes = self.cols / Q4_0_BLOCK * Q4_0_BLOCK_BYTES;
        let row = &self.bytes[id * row_bytes..(id + 1) * row_bytes];
        let mut out = vec![0f32; self.cols];
        for (block, chunk) in row.chunks_exact(Q4_0_BLOCK_BYTES).enumerate() {
            let d = f16_bits_to_f32(u16::from_le_bytes([chunk[0], chunk[1]]));
            for j in 0..16 {
                let q = chunk[2 + j];
                out[block * Q4_0_BLOCK + j] = ((q & 0x0f) as i32 - 8) as f32 * d;
                out[block * Q4_0_BLOCK + j + 16] = ((q >> 4) as i32 - 8) as f32 * d;
            }
        }
        Ok(out)
    }

    /// The rows of `ids` as a [len, cols] f32 tensor on `device`.
    pub(super) fn gather(&self, ids: &[u32], device: &Device) -> Result<Tensor, FactExtractionError> {
        let mut values = Vec::with_capacity(ids.len() * self.cols);
        for &id in ids {
            values.extend(self.row(id)?);
        }
        Tensor::from_vec(values, (ids.len(), self.cols), device).map_err(failed)
    }
}
