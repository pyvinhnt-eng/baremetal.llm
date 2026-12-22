mod support;

use model_format::{Gguf, Limits};
use model_store::{ResidentWeights, WeightError, WeightProvider};
use support::{split_gguf_bytes, synthetic_model};

#[test]
fn resident_provider_serves_single_and_split_tensors() {
    let full = synthetic_model();
    let shards = split_gguf_bytes(&full, 3);
    let views: Vec<&[u8]> = shards.iter().map(|s| s.as_slice()).collect();
    let split = Gguf::parse_shards(&views, &Limits::default()).unwrap();
    let provider = ResidentWeights::new(&split);
    let original = Gguf::parse(&full, &Limits::default()).unwrap();
    for t in original.tensors() {
        assert_eq!(provider.tensor(t.name).unwrap(), t.data);
        let d = provider.descriptor(t.name).unwrap();
        assert_eq!(d.len, t.data.len() as u64);
        assert_eq!(d.shard, split.tensor(t.name).unwrap().shard);
        assert_eq!(d.offset, split.tensor(t.name).unwrap().offset);
    }
    assert_eq!(
        provider.tensor("does.not.exist"),
        Err(WeightError::MissingTensor)
    );
    assert_eq!(
        provider.descriptor("does.not.exist"),
        Err(WeightError::MissingTensor)
    );
    // Design sketch: paged provider is not implemented anywhere.
    let _ = WeightError::NotImplemented("paged");
}
