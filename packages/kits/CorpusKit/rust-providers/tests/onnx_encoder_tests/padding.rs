//! Padding a chunk of token lists, and of pairs, onto an inference shape.

use corpus_kit_providers::onnx_pair_inference::pad_pairs;
use corpus_kit_providers::onnx_span_inference::pad_chunk;

use super::support::*;

#[test]
fn a_chunk_pads_onto_its_shape_with_pad_ids_and_mask_zero() {
    let lists = [vec![101u32, 7592, 102], vec![101, 102], vec![101, 2088, 2003, 3835, 102]];
    let refs: Vec<&Vec<u32>> = lists.iter().collect();
    let (ids, mask) = pad_chunk(&refs, shape(16, 128), 0);
    assert_eq!((ids.len(), mask.len()), (16 * 128, 16 * 128));
    assert_eq!(&ids[0..5], &[101, 7592, 102, 0, 0]);
    assert_eq!(mask[0..5].iter().map(|m| m.to_f32()).collect::<Vec<_>>(), [1.0, 1.0, 1.0, 0.0, 0.0]);
    assert_eq!(&ids[128..130], &[101, 102]);
    assert_eq!(&ids[256..261], &[101, 2088, 2003, 3835, 102]);
    assert!(mask[3 * 128..].iter().all(|m| *m == half::f16::ZERO), "the rows past the chunk are all mask 0");
    assert!(ids[3 * 128..].iter().all(|&id| id == 0), "the rows past the chunk are all pad");
    let none: Vec<u32> = Vec::new();
    let empty: Vec<&Vec<u32>> = vec![&none];
    let (ids, mask) = pad_chunk(&empty, shape(1, 32), 7);
    assert_eq!(ids, vec![7; 32]);
    assert!(mask.iter().all(|m| *m == half::f16::ZERO));
}

#[test]
fn pairs_pad_with_segment_ids_and_the_top_vocabulary_id_survives() {
    use corpus_kit_providers::onnx_tokenizer::PairTokens;
    let long = PairTokens { ids: vec![101, 30521, 102, 9, 102], type_ids: vec![0, 0, 0, 1, 1] };
    let short = PairTokens { ids: vec![101, 102, 3, 102], type_ids: vec![0, 0, 1, 1] };
    let (ids, mask, types) = pad_pairs(&[&long, &short], shape(16, 128), 0);
    assert_eq!(&ids[0..6], &[101, 30521, 102, 9, 102, 0]);
    assert_eq!(&types[0..6], &[0, 0, 0, 1, 1, 0]);
    assert_eq!(mask[0..6].iter().map(|m| m.to_f32()).collect::<Vec<_>>(), [1.0, 1.0, 1.0, 1.0, 1.0, 0.0]);
    assert_eq!(&ids[128..133], &[101, 102, 3, 102, 0]);
    assert_eq!(&types[128..133], &[0, 0, 1, 1, 0]);
    assert!(ids[256..].iter().all(|&id| id == 0) && types[256..].iter().all(|&t| t == 0));
}
