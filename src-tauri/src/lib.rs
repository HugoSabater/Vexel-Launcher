#![deny(clippy::unwrap_used, clippy::expect_used)]

pub mod commands;
pub mod core;
pub mod error;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tauri::Manager;
use tokio::sync::Mutex;

use crate::commands::AppState;
use crate::core::hardware::detect_hardware;
use crate::core::instance::load_or_init_config;
use crate::core::paths::LauncherPaths;

#[cfg(windows)]
struct SingleInstanceGuard {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
// Safety: Win32 mutex HANDLE is owned solely by this RAII guard and closed once on Drop.
unsafe impl Send for SingleInstanceGuard {}
#[cfg(windows)]
unsafe impl Sync for SingleInstanceGuard {}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // Safety: Valid mutex handle acquired by CreateMutexW in acquire_single_instance.
            unsafe {
                let _ = windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\com.vexel.launcher.single_instance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // Safety: Null-terminated UTF-16 name; handle is either wrapped in RAII guard or closed immediately.
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            // If mutex creation unexpectedly fails, allow launch rather than blocking the user.
            return Some(SingleInstanceGuard {
                handle: std::ptr::null_mut(),
            });
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard { handle })
    }
}

#[cfg(not(windows))]
struct SingleInstanceGuard;

#[cfg(not(windows))]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    Some(SingleInstanceGuard)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let Some(_single_instance_guard) = acquire_single_instance() else {
        eprintln!("Vexel Launcher ya se encuentra abierto en otra ventana.");
        return;
    };

    let builder = tauri::Builder::default()
        .setup(|app| {
            let paths = LauncherPaths::resolve()?;
            let hardware = detect_hardware();
            let client = reqwest::Client::builder()
                .user_agent(concat!(
                    "vexel-launcher/",
                    env!("CARGO_PKG_VERSION"),
                    " (https://github.com/HugoSabater/Vexel-Launcher)"
                ))
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(30))
                .build()?;

            let config = tauri::async_runtime::block_on(load_or_init_config(&paths, &hardware))?;

            app.manage(AppState {
                client,
                paths,
                hardware,
                config: Mutex::new(config),
                running_processes: Arc::new(Mutex::new(HashMap::new())),
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::list_minecraft_versions,
            commands::get_live_memory_telemetry,
            commands::save_global_settings,
            commands::create_or_update_profile,
            commands::set_default_profile,
            commands::remove_profile,
            commands::get_jvm_flags_preview,
            commands::list_profile_content,
            commands::get_modrinth_project_details,
            commands::adapt_profile_resource_pack,
            commands::preview_cross_instance_content,
            commands::import_from_instance,
            commands::get_other_instances_recommendations,
            commands::toggle_profile_content,
            commands::delete_profile_content,
            commands::import_profile_content,
            commands::import_profile_content_bytes,
            commands::inject_performance_preset,
            commands::get_profile_optimization_stack,
            commands::get_dynamic_recommendations,
            commands::search_modrinth,
            commands::install_modrinth_item,
            commands::upload_custom_skin_bytes,
            commands::generate_server_skin_command,
            commands::reveal_custom_skin_in_explorer,
            commands::get_player_skin_data,
            commands::set_skin_model,
            commands::get_instance_summary,
            commands::get_launch_command_preview,
            commands::list_installed_javas,
            commands::get_storage_breakdown,
            commands::revalidate_cache_index,
            commands::clean_old_logs,
            commands::reoptimize_instance_configs,
            commands::open_instance_saves_folder,
            commands::open_data_root_folder,
            commands::check_profile_java,
            commands::install_adoptium_java,
            commands::stop_instance,
            commands::open_instance_folder,
            commands::import_mrpack_bytes,
            commands::export_profile_mrpack,
            commands::get_global_game_options,
            commands::save_global_game_options,
            commands::import_global_options_from_instance,
            commands::apply_global_options_to_instance,
            commands::apply_global_options_to_all_instances,
            commands::check_launcher_update,
            commands::open_external_url,
            commands::launch_profile,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        eprintln!("Failed to run Tauri application: {err}");
    }
}
