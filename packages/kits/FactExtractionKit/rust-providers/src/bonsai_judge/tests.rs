use super::*;
use super::float_tensors::float_tensors;
use super::projection::{Projection, Weight};
use super::quantized_rows::{f16_bits_to_f32, QuantizedRows};
use super::rope_frequencies::rope_frequencies;
use candle_core::quantized::{GgmlDType, QMatMul, QTensor};
use candle_core::{DType, Device, Tensor};
use fact_extraction_kit::{FactExtractionError, FactJudge, FactJudgeCandidate, FactJudgment, FactSourceAccess};
use std::collections::HashMap;
use std::path::Path;

#[test]
fn f16_bits_convert_as_ieee_half() {
    assert_eq!(f16_bits_to_f32(0x3c00), 1.0);
    assert_eq!(f16_bits_to_f32(0xc000), -2.0);
    assert_eq!(f16_bits_to_f32(0x0000), 0.0);
    assert_eq!(f16_bits_to_f32(0x0001), 2f32.powi(-24));
    assert_eq!(f16_bits_to_f32(0x7bff), 65504.0);
    assert!(f16_bits_to_f32(0x7c00).is_infinite());
}

#[test]
fn a_q4_0_row_dequantizes_low_then_high_nibbles() {
    // One 32-wide row: d = 0.5, codes 0..15 in the low nibbles, 15..0 in the high.
    let mut block = vec![0x00, 0x38];
    block.extend((0..16u8).map(|j| j | ((15 - j) << 4)));
    let rows = QuantizedRows { bytes: block, rows: 1, cols: 32 };
    let row = rows.row(0).unwrap();
    assert_eq!(row[0], -4.0);
    assert_eq!(row[15], 3.5);
    assert_eq!(row[16], 3.5);
    assert_eq!(row[31], -4.0);
    assert!(rows.row(1).is_err());
}

#[test]
fn the_lora_term_is_scale_times_x_a_transposed_b_transposed() {
    // A 32x32 identity base and rank-8 A and B with known values: y = x W^T + 20 (x A^T) B^T.
    let device = Device::Cpu;
    let base = QTensor::quantize(&Tensor::eye(32, DType::F32, &device).unwrap(), GgmlDType::F32).unwrap();
    let a = Tensor::from_vec((0..8 * 32).map(|i| if i % 33 == 0 { 0.5f32 } else { 0.0 }).collect(), (8, 32), &device).unwrap();
    let b = Tensor::from_vec((0..32 * 8).map(|i| if i == 0 { 0.1f32 } else { 0.0 }).collect(), (32, 8), &device).unwrap();
    let projection = Projection { weight: Weight::Quantized(QMatMul::from_qtensor(base).unwrap()), lora: Some((a, b)) };
    let x = Tensor::from_vec((0..32).map(|i| i as f32 + 1.0).collect::<Vec<_>>(), (1, 1, 32), &device).unwrap();
    let y = projection.forward(&x).unwrap().flatten_all().unwrap().to_vec1::<f32>().unwrap();
    // x A^T: row 0 of A picks x[0] * 0.5 = 0.5; B's [0, 0] = 0.1 sends it to output 0; times 20 = 1.0.
    assert!((y[0] - (1.0 + 1.0)).abs() < 1e-6, "{}", y[0]);
    assert!((y[1] - 2.0).abs() < 1e-6);
    let Weight::Quantized(weight) = &projection.weight else { unreachable!() };
    let plain = Projection { weight: Weight::Quantized(weight.clone()), lora: None };
    assert!((plain.forward(&x).unwrap().flatten_all().unwrap().to_vec1::<f32>().unwrap()[0] - 1.0).abs() < 1e-6);
}

/// The CPU path, which Linux and a Mac without Metal run (`Weight::DenseF16`),
/// against the same 0.01 bar. Run with `--release -- --ignored --nocapture`,
/// one model at a time, and the candle packages in `MOOT_BONSAI_HEADS_JUDGE`
/// / `MOOT_BONSAI_LORA_JUDGE` (either or both).
#[test]
#[ignore = "requires MOOT_BONSAI_HEADS_JUDGE and/or MOOT_BONSAI_LORA_JUDGE naming candle Bonsai packages"]
fn bonsai_judges_on_the_cpu_score_as_the_lab() {
    use serde_json::Value;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Tests/Conformance");
    let vectors: Value = serde_json::from_slice(&std::fs::read(root.join("fact_judge_models_v1.json")).unwrap()).unwrap();
    let candidate = |claim: &str| {
        let c: Value = serde_json::from_str(claim).unwrap();
        FactJudgeCandidate {
            template: c["template"].as_str().unwrap().into(),
            variant: None,
            fields: c["fields"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().into())).collect(),
        }
    };
    let lora_cases = vectors["judges"]["bonsai-lora-v1"]["cases"].as_array().unwrap();
    let manifest = |dir: &std::path::Path| -> Value {
        serde_json::from_slice(&std::fs::read(dir.join("judge_manifest.json")).unwrap()).unwrap()
    };
    let file = |dir: &std::path::Path, role: &str| dir.join(manifest(dir)["files"][role].as_str().unwrap());
    let limit = |dir: &std::path::Path| manifest(dir)["max_tokens"].as_u64().unwrap() as usize;
    let mut ran = false;
    for (env, judge) in [("MOOT_BONSAI_HEADS_JUDGE", "bonsai-heads-v1"), ("MOOT_BONSAI_LORA_JUDGE", "bonsai-lora-v1")] {
        let Ok(dir) = std::env::var(env) else { continue };
        let dir = std::path::PathBuf::from(dir);
        let loaded: Box<dyn FactJudge> = if judge == "bonsai-heads-v1" {
            Box::new(CandleBonsaiHeadsJudge::load_on(&file(&dir, "base"), &file(&dir, "tokenizer"), &file(&dir, "heads"), Device::Cpu, limit(&dir)).unwrap())
        } else {
            Box::new(CandleBonsaiLoRAJudge::load_on(&file(&dir, "base"), &file(&dir, "tokenizer"), &file(&dir, "adapter"), Device::Cpu, limit(&dir)).unwrap())
        };
        let mut worst = 0f64;
        for (case, lora) in vectors["judges"][judge]["cases"].as_array().unwrap().iter().zip(lora_cases) {
            let observed = match loaded.judge(&candidate(lora["claim"].as_str().unwrap()), case["text"].as_str().unwrap(),
                &FactSourceAccess::LOCAL_ONLY).unwrap() {
                FactJudgment::Local { confidence } => confidence,
                other => panic!("an on-device judge answered {other:?}"),
            };
            worst = worst.max((observed - case["p_true"].as_f64().unwrap()).abs());
        }
        println!("bonsai-parity candle-cpu {judge} max_abs_diff={worst}");
        assert!(worst <= 0.01, "{judge} on the CPU: {worst}");
        ran = true;
    }
    assert!(ran, "set MOOT_BONSAI_HEADS_JUDGE or MOOT_BONSAI_LORA_JUDGE");
}

#[test]
fn a_safetensors_value_that_is_not_finite_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    for (name, value) in [("nan", f32::NAN), ("inf", f32::INFINITY), ("finite", 0.5)] {
        let path = dir.path().join(format!("{name}.safetensors"));
        let tensor = Tensor::from_vec(vec![1.0f32, value], 2, &Device::Cpu).unwrap();
        candle_core::safetensors::save(&HashMap::from([("t".to_string(), tensor)]), &path).unwrap();
        let read = float_tensors(&path, "adapter");
        if name == "finite" {
            assert!(read.is_ok());
        } else {
            assert!(matches!(read, Err(FactExtractionError::InvalidRequest(r)) if r.ends_with("holds a value that is not finite")));
        }
    }
}

#[test]
fn a_judge_built_with_max_tokens_out_of_range_is_refused_before_any_file_is_read() {
    // The paths do not exist: reaching a file would refuse with another reason.
    let none = Path::new("/nonexistent/bonsai");
    for bad in [0usize, 2048] {
        let reason = format!("bonsai judge: max_tokens {bad} is outside 1..=2047");
        assert!(matches!(CandleBonsaiHeadsJudge::load(none, none, none, bad), Err(FactExtractionError::InvalidRequest(r)) if r == reason));
        assert!(matches!(CandleBonsaiLoRAJudge::load(none, none, none, bad), Err(FactExtractionError::InvalidRequest(r)) if r == reason));
    }
}

#[test]
fn yarn_frequencies_match_transformers_for_bonsai() {
    // transformers 5.16 _compute_yarn_parameters on Bonsai's config:
    // attention factor 1.138629436111989, inv_freq[:4] = 1.0, 0.8058, 0.6494, 0.5233, inv_freq[-1] = 3.1023e-07.
    let (inv, factor) = rope_frequencies(128, 1_000_000.0, Some((4.0, 8192.0)));
    assert!((factor - 1.138_629_4).abs() < 1e-6);
    for (got, want) in inv.iter().zip([1.0f32, 0.8058, 0.6494, 0.5233]) {
        assert!((got - want).abs() < 1e-4, "{got} vs {want}");
    }
    assert!((inv[63] / 3.1023e-07 - 1.0).abs() < 1e-3, "{}", inv[63]);
}
