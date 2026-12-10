//! Live check that the product's Qwen2 forward (`nuextract_qwen2`) gives
//! candle-transformers' `quantized_qwen2` logits bit for bit on a real GGUF, at
//! a prefill and at the decode steps after it. Ignored by default; an explicit
//! run requires `MOOTX01_TINY_GGUF` naming a Qwen2 GGUF.

use candle_core::quantized::gguf_file;
use candle_core::{Device, Tensor};
use candle_transformers::models::quantized_qwen2::ModelWeights;
use fact_extraction_kit_providers::nuextract_qwen2::NuExtractQwen2;

#[test]
#[ignore = "requires MOOTX01_TINY_GGUF (a Qwen2 GGUF)"]
fn the_product_forward_matches_candles_quantized_qwen2() {
    let gguf = std::env::var("MOOTX01_TINY_GGUF").expect("MOOTX01_TINY_GGUF: Qwen2 GGUF path");
    #[cfg(target_os = "macos")]
    let device = Device::new_metal(0).unwrap_or(Device::Cpu);
    #[cfg(not(target_os = "macos"))]
    let device = Device::Cpu;
    let load = || {
        let mut file = std::fs::File::open(&gguf).unwrap();
        let content = gguf_file::Content::read(&mut file).unwrap();
        (content, file)
    };
    let (content, mut file) = load();
    let mut ours = NuExtractQwen2::from_gguf(content, &mut file, &device).unwrap();
    let (content, mut file) = load();
    let mut theirs = ModelWeights::from_gguf(content, &mut file, &device).unwrap();
    // A 300-token prefill (ids spread over the vocabulary), then 8 decode steps.
    let prompt: Vec<u32> = (0..300u32).map(|i| (i * 7919) % 151_000).collect();
    let input = Tensor::new(prompt.as_slice(), &device).unwrap().unsqueeze(0).unwrap();
    let mut a = ours.forward(&input, 0).unwrap().flatten_all().unwrap().to_vec1::<f32>().unwrap();
    let mut b = theirs.forward(&input, 0).unwrap().flatten_all().unwrap().to_vec1::<f32>().unwrap();
    assert_eq!(a, b, "prefill logits differ");
    for step in 0..8 {
        let next = a.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1)).unwrap().0 as u32;
        let input = Tensor::new(&[next], &device).unwrap().unsqueeze(0).unwrap();
        a = ours.forward(&input, prompt.len() + step).unwrap().flatten_all().unwrap().to_vec1::<f32>().unwrap();
        b = theirs.forward(&input, prompt.len() + step).unwrap().flatten_all().unwrap().to_vec1::<f32>().unwrap();
        assert_eq!(a, b, "decode step {step} logits differ");
    }
}
