//! What an exposed method may return: a value QML takes, nothing, or a
//! `Result` of one, however the `Result` is spelled. The macro sees only
//! the tokens of the return type, so an alias must reach the same place a
//! written-out `Result<T, EngineError>` does.

use ljos_engine::{EngineError, LjosImplInfo, LjosObject, QtObject, TypeTag, Value, ljos_impl};

/// An application's own name for its methods' results.
type Answer<T> = Result<T, EngineError>;

/// The same, with an error of the application's that converts.
type Checked<T> = Result<T, Refusal>;

#[derive(Debug)]
struct Refusal;

impl From<Refusal> for EngineError {
    fn from(_: Refusal) -> Self {
        EngineError::Invoke("refused".into())
    }
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Returns", name = "Oracle", extends = QtObject)]
struct Oracle {
    #[ljos(base)]
    base: QtObject,
}

#[ljos_impl]
impl Oracle {
    #[ljos(invokable)]
    fn twice(&self, n: i32) -> Answer<i32> {
        Ok(n * 2)
    }

    #[ljos(invokable)]
    fn refuse(&self) -> Answer<String> {
        Err(EngineError::Invoke("no".into()))
    }

    #[ljos(invokable)]
    fn half(&self, n: f64) -> Checked<f64> {
        if n < 0.0 { Err(Refusal) } else { Ok(n / 2.0) }
    }

    #[ljos(invokable)]
    fn written_out(&self) -> Result<bool, EngineError> {
        Ok(true)
    }
}

fn ret(name: &str) -> TypeTag {
    Oracle::impl_info()
        .methods
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("{name} is exposed"))
        .ret
}

#[test]
fn an_alias_of_result_declares_its_ok_type() {
    assert_eq!(ret("twice"), TypeTag::Int);
    assert_eq!(ret("refuse"), TypeTag::String);
    assert_eq!(ret("half"), TypeTag::Real);
    assert_eq!(ret("writtenOut"), TypeTag::Bool);
}

#[test]
fn an_alias_of_result_returns_its_value_or_its_error() {
    let e = ljos_engine::Engine::new();
    let o = e.create_native(Oracle::default(), None).unwrap();
    assert_eq!(
        e.invoke_by_name(o, "twice", &[Value::Int(21)]).unwrap(),
        Value::Int(42)
    );
    assert_eq!(
        e.invoke_by_name(o, "half", &[Value::Real(3.0)]).unwrap(),
        Value::Real(1.5)
    );
    let refused = e.invoke_by_name(o, "refuse", &[]).unwrap_err();
    assert!(refused.to_string().contains("no"), "{refused}");
    let refused = e
        .invoke_by_name(o, "half", &[Value::Real(-1.0)])
        .unwrap_err();
    assert!(refused.to_string().contains("refused"), "{refused}");
}
