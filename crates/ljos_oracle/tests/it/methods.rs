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

/// A method that answers later ([`ljos_engine::Promised`]) is recorded as
/// a promise, so the checker lets a script chain `then` on its call.
#[test]
fn a_native_method_that_answers_later_gives_a_promise() {
    let engine = Engine::new();
    let fetcher = MetaBuilder::new("Fetcher")
        .method("fetch", Vec::new(), TypeTag::Promise, None)
        .build_shared();
    engine.register_type("Example", Version::new(1, 0), fetcher);
    let oracle = EngineOracle::from_engine(&engine);
    let ty = oracle
        .module_type("Example", "Fetcher")
        .expect("the native type");
    assert_eq!(
        oracle.method_returns(ty, "fetch").as_deref(),
        Some("Promise<var>")
    );
    assert_eq!(TypeTag::parse("Promise<var>"), TypeTag::Promise);
}

/// The types an app registers are listed by module and name; one with no
/// module, which no file can import, is not.
#[test]
fn the_types_of_a_module_are_listed_by_name() {
    let engine = Engine::new();
    engine.register_type(
        "Example",
        Version::new(1, 0),
        MetaBuilder::new("Counter").build_shared(),
    );
    engine.register_type(
        "",
        Version::new(1, 0),
        MetaBuilder::new("Nameless").build_shared(),
    );
    let oracle = EngineOracle::from_engine(&engine);
    let named: Vec<_> = oracle.named_types().collect();
    assert!(named.contains(&("Example", "Counter")), "{named:?}");
    assert!(named.iter().all(|(uri, _)| !uri.is_empty()), "{named:?}");
}
