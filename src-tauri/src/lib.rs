pub mod auth;
pub mod bepinex;
pub mod cfg_editor;
pub mod commands;
pub mod crypto;
pub mod diagnostics;
pub mod discord_rpc;
pub mod external_mods;
pub mod fmrpack;
pub mod game_detect;
pub mod installer;
pub mod license;
pub mod manager_photo;
pub mod manifest;
pub mod security;
pub mod showcase;
pub mod stadium_mappings;
pub mod state;
pub mod telemetry;
pub mod updater;
pub mod vfs;

use std::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let ctx = commands::init_app_context();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(ctx))
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::detect_games_cmd,
            commands::check_fm_running_cmd,
            commands::scan_external_mods_cmd,
            commands::toggle_external_mod_cmd,
            commands::set_game_dir,
            commands::set_library_dir,
            commands::inspect_bepinex_cmd,
            commands::install_bepinex_cmd,
            commands::fix_bepinex_proxy_cmd,
            commands::enable_doorstop_cmd,
            commands::read_bepinex_log_cmd,
            commands::get_catalog_cmd,
            commands::inspect_local_mod_cmd,
            commands::install_local_mod,
            commands::install_spiker_local,
            commands::install_remote_mod,
            commands::update_mod_with_delta_cmd,
            commands::toggle_mod,
            commands::toggle_mod_fm_target_cmd,
            commands::sync_all_graphics_to_target_cmd,
            commands::add_custom_fm_target_cmd,
            commands::uninstall_mod,
            commands::switch_mod_version,
            commands::rollback_snapshot_cmd,
            commands::flush_pending_queue,
            commands::create_profile,
            commands::switch_profile,
            commands::delete_profile,
            commands::export_profile,
            commands::import_profile,
            commands::read_mod_cfg,
            commands::save_mod_cfg,
            commands::launch_game_cmd,
            commands::set_active_launch_game_cmd,
            commands::backup_saves_cmd,
            commands::list_auto_save_backups_cmd,
            commands::trigger_auto_save_backup_cmd,
            commands::restore_auto_save_backup_cmd,
            commands::auth_get_session_cmd,
            commands::auth_login_cmd,
            commands::auth_register_cmd,
            commands::auth_resend_verification_cmd,
            commands::auth_logout_cmd,
            commands::detect_user_country_cmd,
            commands::get_entitlements_cmd,
            commands::redeem_pro_code_cmd,
            commands::resolve_mod_download_url_cmd,
            commands::fetch_and_write_mod_license_cmd,
            commands::get_my_custom_orders_cmd,
            commands::install_custom_order_cmd,
            commands::submit_creator_application_cmd,
            commands::submit_bug_report_cmd,
            commands::open_folder_cmd,
            commands::open_external_url_cmd,
            commands::save_settings_cmd,
            commands::fetch_news_cmd,
            commands::fetch_showcase_cmd,
            commands::check_updates_cmd,
            commands::apply_launcher_update_cmd,
            commands::run_diagnostics_cmd,
            commands::repair_vfs_cmd,
            commands::clear_fm_cache_cmd,
            commands::export_support_log_bundle_cmd,
            commands::upload_diagnostics_telemetry_cmd,
            commands::get_legal_docs_cmd,
            commands::apply_performance_profile_cmd,
            commands::set_commentator_mode_cmd,
            commands::get_real_name_fix_status_cmd,
            commands::toggle_real_name_fix_cmd,
            commands::get_extras_status_cmd,
            commands::install_graphics_pack_cmd,
            commands::report_telemetry_error_cmd,
            commands::get_manager_photo_state_cmd,
            commands::upload_manager_photo_cmd,
            commands::save_manager_photo_settings_cmd,
            commands::remove_manager_photo_cmd,
            commands::pause_mod_download_cmd,
            commands::cancel_mod_download_cmd,
            commands::get_stadium_mappings,
            commands::save_stadium_mappings,
            commands::reset_stadium_mappings,
            commands::set_external_stadium_priority,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FMRedux Launcher");
}
