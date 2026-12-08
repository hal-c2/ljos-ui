use ljos_engine::{Engine, MetaBuilder, TypeTag, Version};
use ljos_front::TypeOracle;
use ljos_oracle::{EngineOracle, EngineType};

/// A native method gives the type its description records; one that
/// gives nothing tells the checker nothing, and the call is `unknown`.
#[test]
fn a_native_method_gives_what_its_description_says() {
    let engine = Engine::new();
    let counter = MetaBuilder::new("Counter")
        .method("total", Vec::new(), TypeTag::Int, None)
        .method("reset", Vec::new(), TypeTag::Void, None)
        .build_shared();
    engine.register_type("Example", Version::new(1, 0), counter);
    let oracle = EngineOracle::from_engine(&engine);
    let ty = oracle
        .module_type("Example", "Counter")
        .expect("the native type");
    assert!(matches!(ty, EngineType::Native(_)), "{ty:?}");
    assert!(oracle.has_method(ty, "total"));
    assert!(!oracle.has_method(ty, "nothing"));
    assert_eq!(oracle.method_returns(ty, "total").as_deref(), Some("int"));
    assert_eq!(oracle.method_returns(ty, "reset"), None);
}
