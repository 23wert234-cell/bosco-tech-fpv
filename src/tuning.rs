// Loads the original game's tuning data (extracted uasset floats keyed by
// byte offset) so replica constants can be anchored to the real game files
// instead of invented numbers. See /data/agent-home/tryp-fpv/tuning.json.
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::collections::HashMap;
use std::sync::OnceLock;

static TABLE: OnceLock<HashMap<String, HashMap<i64, f64>>> = OnceLock::new();

fn table() -> &'static HashMap<String, HashMap<i64, f64>> {
    TABLE.get_or_init(|| {
        let path = std::env::var("TRYP_TUNING")
            .unwrap_or_else(|_| "/data/agent-home/tryp-fpv/tuning.json".into());
        let mut out = HashMap::new();
        if let Ok(txt) = std::fs::read_to_string(path) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if let Some(obj) = v.as_object() {
                    for (k, e) in obj {
                        let mut m = HashMap::new();
                        if let Some(floats) = e.get("floats").and_then(|f| f.as_array()) {
                            for pair in floats {
                                if let (Some(o), Some(v)) = (pair.get(0), pair.get(1)) {
                                    if let (Some(o), Some(v)) = (o.as_i64(), v.as_f64()) {
                                        m.insert(o, v);
                                    }
                                }
                            }
                        }
                        out.insert(k.clone(), m);
                    }
                }
            }
        }
        out
    })
}

/// Value stored at byte offset `off` inside asset `name` in tuning.json,
/// or `default` when the file/offset is missing.
pub fn val(name: &str, off: i64, default: f32) -> f32 {
    table()
        .get(name)
        .and_then(|m| m.get(&off).copied())
        .map(|v| v as f32)
        .unwrap_or(default)
}
