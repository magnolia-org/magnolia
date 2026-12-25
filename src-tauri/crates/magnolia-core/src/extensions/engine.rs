//! runs scripts. rhai and the requests scripts make are blocking, so everything here has to be
//! called through `spawn_blocking`.

use rhai::{Dynamic, Engine, FuncArgs, Map as RhaiMap, Scope, AST};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use super::manifest::{ExtensionManifest, FieldDef, FieldType};
use super::{host_api, LoadedExtension};

/// runs a script's `manifest()` and checks what it says.
pub(super) fn read_manifest(source: &str) -> Result<ExtensionManifest, String> {
    let answer = run(source, "manifest", ())?;
    let manifest: ExtensionManifest =
        rhai::serde::from_dynamic(&answer).map_err(|e| format!("invalid manifest: {e}"))?;
    manifest.validate()?;
    Ok(manifest)
}

/// calls one of a script's functions with `context`, plus the user's settings as `ctx.fields`.
pub(super) fn call(extension: &LoadedExtension, function: &str, context: &impl Serialize) -> Result<Dynamic, String> {
    let mut context: RhaiMap = rhai::serde::to_dynamic(context)
        .map_err(|e| e.to_string())?
        .try_cast()
        .ok_or("the context of a script has to be a map")?;
    let fields = field_values(&extension.manifest.fields, &extension.field_values);
    context.insert("fields".into(), fields.into());
    run(&extension.source, function, (context,))
}

/// like `call`, for functions that return a list. entries that make no sense are skipped.
pub(super) fn call_for_list<T: DeserializeOwned>(
    extension: &LoadedExtension,
    function: &str,
    context: &impl Serialize,
) -> Result<Vec<T>, String> {
    let entries = call(extension, function, context)?
        .into_array()
        .map_err(|actual| format!("{function}() must return an array, got {actual}"))?;
    let read = |entry: &Dynamic| {
        rhai::serde::from_dynamic(entry)
            .inspect_err(|e| log::warn!("[extension {}] skipping what {function}() returned: {e}", extension.id))
            .ok()
    };
    Ok(entries.iter().filter_map(read).collect())
}

fn run(source: &str, function: &str, arguments: impl FuncArgs) -> Result<Dynamic, String> {
    let script = compile(source)?;
    engine()
        .call_fn(&mut Scope::new(), &script, function, arguments)
        .map_err(|e| format!("{function}() failed: {e}"))
}

/// one engine for every script, since registering all the functions takes a while.
fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut engine = Engine::new();
        // stops scripts that never end or eat up the memory. a request counts as one operation
        engine.set_max_operations(50_000_000);
        engine.set_max_expr_depths(256, 256);
        engine.set_max_call_levels(64);
        engine.set_max_string_size(32 * 1024 * 1024);
        engine.set_max_array_size(200_000);
        engine.set_max_map_size(50_000);

        engine.on_print(|text| log::info!("[extension] {text}"));
        engine.on_debug(|text, _, position| log::debug!("[extension] {text} @ {position:?}"));
        host_api::register(&mut engine);
        engine
    })
}

fn compile(source: &str) -> Result<Arc<AST>, String> {
    static SCRIPTS: OnceLock<Mutex<HashMap<String, Arc<AST>>>> = OnceLock::new();
    let scripts = SCRIPTS.get_or_init(Mutex::default);
    if let Some(script) = scripts.lock().unwrap_or_else(PoisonError::into_inner).get(source) {
        return Ok(script.clone());
    }
    let script = Arc::new(engine().compile(source).map_err(|e| format!("the script has an error: {e}"))?);
    scripts.lock().unwrap_or_else(PoisonError::into_inner).insert(source.to_string(), script.clone());
    Ok(script)
}

/// the user's settings, each in the type its field asks for.
fn field_values(fields: &[FieldDef], values: &HashMap<String, String>) -> RhaiMap {
    let default = |field: &FieldDef| match &field.default {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };
    fields
        .iter()
        .map(|field| {
            let text = values.get(&field.key).cloned().unwrap_or_else(|| default(field));
            let value: Dynamic = match field.field_type {
                FieldType::Checkbox => (text == "true").into(),
                FieldType::Number => text.trim().parse::<i64>().unwrap_or(0).into(),
                FieldType::Text | FieldType::Select => text.into(),
            };
            (field.key.as_str().into(), value)
        })
        .collect()
}
