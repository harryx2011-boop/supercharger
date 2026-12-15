//! CUDA tab (plan 2026-11-07-lively Q72, Q91): driver and CUDA versions, compute capability,
//! whether PyTorch and Ollama use the GPU, VRAM per app (spill alert data), and user-level
//! environment presets with undo.

mod nvml;
mod ollama;
mod presets;
mod torch;
mod vram;

use serde_json::{json, Value};

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

fn info(probe_torch: bool) -> Value {
    let n = nvml::read();
    let torch = if probe_torch { torch::probe() } else { json!({ "found": false, "message": "not checked (probeTorch)" }) };
    json!({
        "gpuName": n.gpu_name,
        "driver": n.driver,
        "cudaVersion": n.cuda_version,
        "computeCapability": n.compute_capability,
        "torch": torch,
        "ollama": ollama::info(),
    })
}

#[tauri::command]
pub async fn cuda_info(probe_torch: Option<bool>) -> Result<Value, String> {
    blocking(move || info(probe_torch == Some(true))).await
}

#[tauri::command]
pub async fn cuda_vram_apps() -> Result<Value, String> {
    blocking(vram::apps).await?.map(Value::from)
}

#[tauri::command]
pub async fn cuda_presets() -> Result<Value, String> {
    blocking(|| Value::from(presets::list())).await
}

#[tauri::command]
pub async fn cuda_preset_set(id: String, on: bool) -> Result<Value, String> {
    blocking(move || match presets::set(&id, on) {
        Ok(()) => json!({ "ok": true }),
        Err(m) => json!({ "ok": false, "message": m }),
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_cuda_info_without_torch() {
        let v = info(false);
        println!("cuda_info(probeTorch=false): {v:#}");
        assert_eq!(v["torch"]["found"], false);
    }

    #[test]
    fn live_cuda_info_with_torch() {
        let t = std::time::Instant::now();
        let v = info(true);
        println!("cuda_info(probeTorch=true) in {:?}: torch {}", t.elapsed(), v["torch"]);
        assert!(v["torch"]["found"].is_boolean());
    }

    #[test]
    fn live_vram_apps() {
        let apps = vram::apps().unwrap();
        println!("cuda_vram_apps ({}): {}", apps.len(), Value::from(apps.iter().take(8).cloned().collect::<Vec<_>>()));
    }
}
