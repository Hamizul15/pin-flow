use crate::config::{AnchorSide, Language, ManageMode, RemainingMode, ThemeMode};
use crate::hotkey::HotkeyAction;
use crate::state::PinSource;

pub struct Strings {
    pub nav_layout: &'static str,
    pub nav_shortcuts: &'static str,
    pub nav_filter: &'static str,
    pub nav_settings: &'static str,

    pub status_active: &'static str,
    pub status_paused: &'static str,
    pub status_paused_fullscreen: &'static str,
    pub sidebar_status_on: &'static str,
    pub sidebar_status_paused: &'static str,
    pub sidebar_status_fullscreen: &'static str,
    pub btn_pause: &'static str,
    pub btn_resume: &'static str,
    pub btn_arrange_now: &'static str,
    pub btn_more_options: &'static str,
    pub btn_more_short: &'static str,
    pub menu_quick_guide: &'static str,
    pub menu_restore_layout: &'static str,
    pub menu_hide_to_tray: &'static str,
    pub menu_exit_pinflow: &'static str,
    pub menu_reload_settings: &'static str,
    pub msg_config_reloaded: &'static str,

    pub action_needed_prefix: &'static str,
    pub btn_restore_default_config: &'static str,
    pub btn_dismiss: &'static str,
    pub btn_close: &'static str,

    pub layout_title: &'static str,
    pub layout_subtitle: &'static str,
    pub scanning_windows: &'static str,
    pub label_display: &'static str,
    pub label_detecting: &'static str,
    pub btn_restore_previous: &'static str,
    pub btn_reenable_rules: &'static str,
    pub card_pin_window: &'static str,
    pub btn_refresh_list: &'static str,
    pub empty_eligible_windows: &'static str,
    pub choose_window: &'static str,
    pub search_windows_hint: &'static str,
    pub btn_pin_window: &'static str,
    pub resume_to_pin_tip: &'static str,
    pub btn_create_rule: &'static str,
    pub card_pinned_side_size: &'static str,
    pub desc_pinned_side_size: &'static str,
    pub card_window_spacing: &'static str,
    pub desc_window_spacing: &'static str,
    pub card_planned_arrangement: &'static str,
    pub card_arranged_windows: &'static str,
    pub empty_slots_need_pin: &'static str,
    pub empty_slots_none: &'static str,
    pub role_pin: &'static str,
    pub role_tile: &'static str,

    pub preview_detecting_displays: &'static str,
    pub preview_pinned_window: &'static str,
    pub preview_no_anchor: &'static str,
    pub preview_title: &'static str,
    pub preview_layout_label: &'static str,
    pub preview_focus_tip: &'static str,
    pub preview_split_tip: &'static str,
    pub preview_focus_desc: &'static str,
    pub preview_split_desc: &'static str,
    pub preview_taskbar: &'static str,
    pub preview_pinned_badge: &'static str,
    pub preview_preview_badge: &'static str,
    pub preview_empty_need_pin: &'static str,
    pub preview_empty_no_remaining: &'static str,
    pub preview_managed_window: &'static str,
    pub btn_switch_side: &'static str,
    pub btn_unpin: &'static str,
    pub preview_choose_window_above: &'static str,
    pub preview_drag_divider: &'static str,

    pub rules_title: &'static str,
    pub rules_subtitle: &'static str,
    pub rules_configured: &'static str,
    pub rules_empty: &'static str,
    pub rules_priority_note: &'static str,
    pub rules_toggle_tooltip: &'static str,
    pub rules_enabled: &'static str,
    pub rules_disabled: &'static str,
    pub btn_edit: &'static str,
    pub btn_move_up: &'static str,
    pub btn_move_down: &'static str,
    pub btn_confirm_delete: &'static str,
    pub btn_cancel: &'static str,
    pub btn_delete: &'static str,
    pub rules_any_title: &'static str,
    pub rules_edit_title: &'static str,
    pub rules_create_title: &'static str,
    pub rules_fill_from_open: &'static str,
    pub rules_field_name: &'static str,
    pub rules_hint_name: &'static str,
    pub rules_field_process: &'static str,
    pub rules_hint_process: &'static str,
    pub rules_field_title: &'static str,
    pub rules_hint_title: &'static str,
    pub rules_field_side_size: &'static str,
    pub rules_checkbox_enabled: &'static str,
    pub btn_cancel_editing: &'static str,
    pub btn_save_changes: &'static str,
    pub btn_add_rule: &'static str,
    pub rules_err_process_required: &'static str,

    pub filter_title: &'static str,
    pub filter_subtitle: &'static str,
    pub filter_mode_title: &'static str,
    pub filter_mode_ignored: &'static str,
    pub filter_mode_whitelist: &'static str,
    pub filter_list_whitelist: &'static str,
    pub filter_list_ignored: &'static str,
    pub filter_hint_process: &'static str,
    pub btn_add_process: &'static str,
    pub filter_quick_add: &'static str,
    pub filter_empty: &'static str,
    pub btn_remove: &'static str,

    pub hotkeys_title: &'static str,
    pub hotkeys_subtitle: &'static str,
    pub btn_record: &'static str,
    pub btn_clear: &'static str,
    pub hotkeys_press_prompt: &'static str,
    pub hotkeys_pending_unbound: &'static str,
    pub hotkeys_unbound: &'static str,
    pub hotkeys_registered: &'static str,
    pub hotkeys_failed_default: &'static str,
    pub hotkeys_pending_apply: &'static str,
    pub btn_apply_shortcuts: &'static str,
    pub btn_reset_defaults: &'static str,
    pub hotkeys_unavailable: &'static str,
    pub hotkeys_all_registered: &'static str,

    pub settings_title: &'static str,
    pub settings_subtitle: &'static str,
    pub settings_sec_appearance: &'static str,
    pub settings_language: &'static str,
    pub settings_language_desc: &'static str,
    pub settings_theme: &'static str,
    pub settings_theme_desc: &'static str,
    pub settings_sec_behavior: &'static str,
    pub settings_startup: &'static str,
    pub settings_startup_desc: &'static str,
    pub settings_pause_fullscreen: &'static str,
    pub settings_pause_fullscreen_desc: &'static str,
    pub settings_tile_without_pin: &'static str,
    pub settings_tile_without_pin_desc: &'static str,
    pub settings_show_osd: &'static str,
    pub settings_show_osd_desc: &'static str,
    pub settings_sec_config: &'static str,
    pub settings_config_file: &'static str,
    pub settings_app_actions: &'static str,
    pub settings_app_actions_desc: &'static str,
    pub settings_on: &'static str,
    pub settings_off: &'static str,
    pub settings_using_pinflow: &'static str,
    pub btn_open_config_folder: &'static str,
    pub settings_restore_desc: &'static str,
    pub welcome_title: &'static str,
    pub btn_get_started: &'static str,

    pub guide_1: &'static str,
    pub guide_2: &'static str,
    pub guide_3: &'static str,
    pub guide_4: &'static str,
    pub guide_5: &'static str,
    pub guide_6: &'static str,

    pub tray_paused: &'static str,
    pub tray_paused_fullscreen: &'static str,
    pub tray_active_none: &'static str,
    pub tray_resume: &'static str,
    pub tray_pause: &'static str,
    pub tray_arrange: &'static str,
    pub tray_restore: &'static str,
    pub tray_reenable_rules: &'static str,
    pub tray_swap_side: &'static str,
    pub tray_unpin: &'static str,
    pub tray_no_windows: &'static str,
    pub tray_pin_open_window: &'static str,
    pub tray_open_settings: &'static str,
    pub tray_exit: &'static str,

    pub err_no_active_window: &'static str,
    pub err_active_cannot_pin: &'static str,
    pub err_resume_before_pin: &'static str,
    pub err_window_closed: &'static str,
    pub err_display_disconnected: &'static str,
    pub msg_side_updated: &'static str,
    pub msg_size_side_updated: &'static str,
    pub msg_rules_reenabled: &'static str,
    pub msg_windows_arranged: &'static str,
    pub msg_unpinned: &'static str,
    pub msg_window_pinned: &'static str,
    pub msg_paused: &'static str,
    pub msg_resumed: &'static str,
    pub msg_restored: &'static str,
    pub msg_some_arrange_failed: &'static str,
    pub msg_paused_fullscreen: &'static str,
}

pub static EN: Strings = Strings {
    nav_layout: "Window layout",
    nav_shortcuts: "Shortcuts",
    nav_filter: "Window filter",
    nav_settings: "Settings & help",

    status_active: "Auto-layout on",
    status_paused: "Auto-layout paused",
    status_paused_fullscreen: "Paused (fullscreen)",
    sidebar_status_on: "Active",
    sidebar_status_paused: "Paused",
    sidebar_status_fullscreen: "Fullscreen",
    btn_pause: "Pause auto-layout",
    btn_resume: "Resume auto-layout",
    btn_arrange_now: "Arrange now",
    btn_more_options: "More options",
    btn_more_short: "More",
    menu_quick_guide: "Quick guide",
    menu_restore_layout: "Restore previous layout",
    menu_hide_to_tray: "Hide to tray",
    menu_exit_pinflow: "Exit PinFlow",
    menu_reload_settings: "Reload settings",
    msg_config_reloaded: "Configuration reloaded from disk.",

    action_needed_prefix: "Action needed:",
    btn_restore_default_config: "Restore Default Config",
    btn_dismiss: "Dismiss",
    btn_close: "Close",

    layout_title: "Window layout",
    layout_subtitle: "Pin a window to one side of your screen. PinFlow arranges the rest.",
    scanning_windows: "Scanning open windows and monitor work areas...",
    label_display: "Display",
    label_detecting: "Detecting…",
    btn_restore_previous: "Restore previous layout",
    btn_reenable_rules: "Re-enable auto rules",
    card_pin_window: "Pin a window",
    btn_refresh_list: "Refresh list",
    empty_eligible_windows:
        "No eligible windows are currently open. Open an application window and click Refresh.",
    choose_window: "Choose window",
    search_windows_hint: "Search windows",
    btn_pin_window: "Pin window",
    resume_to_pin_tip: "Resume auto-layout to pin a window.",
    btn_create_rule: "Create rule",
    card_pinned_side_size: "Pinned side and size",
    desc_pinned_side_size: "Choose where to dock and how much space to reserve.",
    card_window_spacing: "Window spacing",
    desc_window_spacing: "Leave a gap between arranged windows.",
    card_planned_arrangement: "Planned arrangement",
    card_arranged_windows: "Arranged windows",
    empty_slots_need_pin: "Pin a window above to arrange windows on this display.",
    empty_slots_none: "No windows are currently assigned to layout slots on this monitor.",
    role_pin: "PIN",
    role_tile: "TILE",

    preview_detecting_displays: "Detecting connected displays...",
    preview_pinned_window: "Pinned Window",
    preview_no_anchor: "No anchor pinned",
    preview_title: "Display preview",
    preview_layout_label: "Layout",
    preview_focus_tip: "Give the active application all remaining space.",
    preview_split_tip: "Arrange all eligible windows in the remaining space.",
    preview_focus_desc: "The active app fills the remaining space.",
    preview_split_desc: "All eligible apps share the remaining space.",
    preview_taskbar: "Taskbar",
    preview_pinned_badge: "Pinned",
    preview_preview_badge: "Preview",
    preview_empty_need_pin: "Pin a window above to start arranging",
    preview_empty_no_remaining: "No remaining windows on this monitor",
    preview_managed_window: "Managed Window",
    btn_switch_side: "Switch side",
    btn_unpin: "Unpin",
    preview_choose_window_above: "Choose a window above to pin it.",
    preview_drag_divider: "Drag the divider to resize.",

    rules_title: "Auto rules",
    rules_subtitle: "Automatically pin matching windows when they open or change title.",
    rules_configured: "Configured Rules",
    rules_empty: "No auto rules yet. Choose an open window below to create one.",
    rules_priority_note: "Highest priority first. The first matching rule on each display wins.",
    rules_toggle_tooltip: "Enable or disable this rule",
    rules_enabled: "Enabled",
    rules_disabled: "Disabled",
    btn_edit: "Edit",
    btn_move_up: "Move up",
    btn_move_down: "Move down",
    btn_confirm_delete: "Confirm delete",
    btn_cancel: "Cancel",
    btn_delete: "Delete",
    rules_any_title: "Any title",
    rules_edit_title: "Edit rule",
    rules_create_title: "Create rule",
    rules_fill_from_open: "Fill from open window:",
    rules_field_name: "Rule Name",
    rules_hint_name: "e.g. WhatsApp Call",
    rules_field_process: "Process (.exe)",
    rules_hint_process: "e.g. WhatsApp.exe",
    rules_field_title: "Title Contains",
    rules_hint_title: "Optional substring, e.g. Call",
    rules_field_side_size: "Anchor Side & Size",
    rules_checkbox_enabled: "Rule enabled",
    btn_cancel_editing: "Cancel editing",
    btn_save_changes: "Save changes",
    btn_add_rule: "Add rule",
    rules_err_process_required:
        "Process executable name is required (for example WhatsApp.exe).",

    filter_title: "Window filter",
    filter_subtitle: "Choose which applications are automatically tiled in the remaining workspace.",
    filter_mode_title: "Remaining-Space Management Mode",
    filter_mode_ignored: "Tile all open windows except Ignored list",
    filter_mode_whitelist: "Tile only Whitelisted apps",
    filter_list_whitelist: "Whitelisted Processes (Auto-Tiled in Remaining Space)",
    filter_list_ignored: "Ignored Processes (Excluded from Remaining-Space Tiling)",
    filter_hint_process: "Process executable, e.g. Taskmgr.exe",
    btn_add_process: "Add Process",
    filter_quick_add: "Quick add running:",
    filter_empty: "This list is currently empty. Add a process name above.",
    btn_remove: "Remove",

    hotkeys_title: "Shortcuts",
    hotkeys_subtitle:
        "Record a shortcut using Ctrl, Alt, or Win with a key. Press Escape to cancel. Super means the Windows key.",
    btn_record: "Record",
    btn_clear: "Clear",
    hotkeys_press_prompt: "Press a shortcut…",
    hotkeys_pending_unbound: "Pending Apply (Unbound)",
    hotkeys_unbound: "Unbound",
    hotkeys_registered: "Registered",
    hotkeys_failed_default: "Failed to register",
    hotkeys_pending_apply: "Pending Apply",
    btn_apply_shortcuts: "Apply Shortcuts",
    btn_reset_defaults: "Reset to Defaults",
    hotkeys_unavailable: "Shortcut registration is unavailable. Restart PinFlow.",
    hotkeys_all_registered: "All shortcuts registered.",

    settings_title: "Settings & help",
    settings_subtitle: "Personalize appearance, startup, automation behavior, and configuration.",
    settings_sec_appearance: "Appearance & language",
    settings_language: "Language",
    settings_language_desc: "Choose your preferred display language.",
    settings_theme: "Theme",
    settings_theme_desc: "Choose light, dark, or match your Windows color mode.",
    settings_sec_behavior: "Behavior & startup",
    settings_startup: "Start PinFlow with Windows",
    settings_startup_desc: "Startup opens PinFlow in the system tray.",
    settings_pause_fullscreen: "Pause automatically during fullscreen apps",
    settings_pause_fullscreen_desc:
        "Temporarily suspends auto-tiling while a fullscreen video, presentation, or game is active.",
    settings_tile_without_pin: "Arrange windows even when nothing is pinned",
    settings_tile_without_pin_desc:
        "When off, PinFlow leaves your windows untouched on displays without a pinned window.",
    settings_show_osd: "Show on-screen feedback for global shortcuts",
    settings_show_osd_desc:
        "Displays a brief non-intrusive toast when triggering PinFlow hotkeys.",
    settings_sec_config: "Layout & configuration",
    settings_config_file: "Configuration file",
    settings_app_actions: "Application",
    settings_app_actions_desc: "Reload settings from disk or exit PinFlow completely.",
    settings_on: "On",
    settings_off: "Off",
    settings_using_pinflow: "Using PinFlow",
    btn_open_config_folder: "Open config folder",
    settings_restore_desc:
        "Restore pauses auto-layout and restores saved window positions and maximized states.",
    welcome_title: "Welcome to PinFlow",
    btn_get_started: "Get started",

    guide_1: "Choose a display, select an open window, then click Pin window.",
    guide_2:
        "Focus gives the active app the remaining space. Split arranges all eligible apps in that space.",
    guide_3:
        "Create rule can pin an app automatically when its process and title match. Rules run from top to bottom on each display.",
    guide_4:
        "Unpin suspends auto rules for that window until it closes. Re-enable auto rules clears the suspension.",
    guide_5:
        "Restore previous layout returns moved windows to their saved positions and pauses auto-layout.",
    guide_6:
        "Closing this window keeps PinFlow in the system tray. Use More options > Exit PinFlow to quit.",

    tray_paused: "PinFlow: Paused",
    tray_paused_fullscreen: "PinFlow: Paused (fullscreen app active)",
    tray_active_none: "PinFlow: Active (No anchor pinned)",
    tray_resume: "Resume Auto-Layout",
    tray_pause: "Pause Auto-Layout",
    tray_arrange: "Arrange windows",
    tray_restore: "Restore previous layout",
    tray_reenable_rules: "Re-enable auto rules on selected display",
    tray_swap_side: "Swap Anchor Side",
    tray_unpin: "Unpin Current Anchor",
    tray_no_windows: "No eligible windows open",
    tray_pin_open_window: "Pin Open Window",
    tray_open_settings: "Open Settings",
    tray_exit: "Exit PinFlow",

    err_no_active_window: "No active window to pin.",
    err_active_cannot_pin: "The active window cannot be pinned.",
    err_resume_before_pin: "Resume auto-layout before pinning a window.",
    err_window_closed: "Selected window is no longer visible or open.",
    err_display_disconnected: "The window's display is no longer connected.",
    msg_side_updated: "Pinned side updated.",
    msg_size_side_updated: "Pinned size and side updated.",
    msg_rules_reenabled: "Auto rules re-enabled for this display.",
    msg_windows_arranged: "Windows arranged.",
    msg_unpinned: "Window unpinned. Auto rules for this window are suspended until it closes.",
    msg_window_pinned: "Window pinned.",
    msg_paused: "Auto-layout paused.",
    msg_resumed: "Auto-layout resumed.",
    msg_restored: "Previous layout restored. Auto-layout is paused.",
    msg_some_arrange_failed: "Some windows could not be arranged. Check the error above.",
    msg_paused_fullscreen: "Auto-layout paused while a fullscreen app is active.",
};

pub static ID: Strings = Strings {
    nav_layout: "Tata letak jendela",
    nav_shortcuts: "Pintasan",
    nav_filter: "Filter jendela",
    nav_settings: "Pengaturan & bantuan",

    status_active: "Tata letak aktif",
    status_paused: "Tata letak dijeda",
    status_paused_fullscreen: "Dijeda (layar penuh)",
    sidebar_status_on: "Aktif",
    sidebar_status_paused: "Dijeda",
    sidebar_status_fullscreen: "Layar penuh",
    btn_pause: "Jeda tata letak",
    btn_resume: "Lanjutkan tata letak",
    btn_arrange_now: "Tata sekarang",
    btn_more_options: "Opsi lainnya",
    btn_more_short: "Lainnya",
    menu_quick_guide: "Panduan singkat",
    menu_restore_layout: "Pulihkan tata letak sebelumnya",
    menu_hide_to_tray: "Sembunyikan ke tray",
    menu_exit_pinflow: "Keluar dari PinFlow",
    menu_reload_settings: "Muat ulang pengaturan",
    msg_config_reloaded: "Konfigurasi berhasil dimuat ulang dari disk.",

    action_needed_prefix: "Perlu perhatian:",
    btn_restore_default_config: "Pulihkan Pengaturan Bawaan",
    btn_dismiss: "Tutup",
    btn_close: "Tutup",

    layout_title: "Tata letak jendela",
    layout_subtitle: "Sematkan satu jendela ke sisi layar. PinFlow menata sisanya.",
    scanning_windows: "Memindai jendela terbuka dan area kerja monitor...",
    label_display: "Layar",
    label_detecting: "Mendeteksi…",
    btn_restore_previous: "Pulihkan tata letak sebelumnya",
    btn_reenable_rules: "Aktifkan lagi aturan otomatis",
    card_pin_window: "Sematkan jendela",
    btn_refresh_list: "Segarkan daftar",
    empty_eligible_windows:
        "Belum ada jendela yang memenuhi syarat. Buka aplikasi lain lalu klik Segarkan daftar.",
    choose_window: "Pilih jendela",
    search_windows_hint: "Cari jendela",
    btn_pin_window: "Sematkan",
    resume_to_pin_tip: "Lanjutkan tata letak otomatis untuk menyematkan jendela.",
    btn_create_rule: "Buat aturan",
    card_pinned_side_size: "Sisi dan ukuran sematan",
    desc_pinned_side_size: "Pilih sisi tempel dan seberapa besar ruang yang dicadangkan.",
    card_window_spacing: "Jarak antarjendela",
    desc_window_spacing: "Sisakan jarak di antara jendela yang ditata.",
    card_planned_arrangement: "Rencana penataan",
    card_arranged_windows: "Jendela tertata",
    empty_slots_need_pin: "Sematkan jendela di atas untuk mulai menata layar ini.",
    empty_slots_none: "Belum ada jendela yang menempati slot di layar ini.",
    role_pin: "SEMAT",
    role_tile: "TATA",

    preview_detecting_displays: "Mendeteksi layar terhubung...",
    preview_pinned_window: "Jendela Disematkan",
    preview_no_anchor: "Belum ada sematan",
    preview_title: "Pratinjau layar",
    preview_layout_label: "Tata letak",
    preview_focus_tip: "Berikan seluruh ruang sisa kepada aplikasi yang sedang aktif.",
    preview_split_tip: "Bagi ruang sisa untuk semua jendela yang memenuhi syarat.",
    preview_focus_desc: "Aplikasi aktif memenuhi seluruh ruang sisa.",
    preview_split_desc: "Semua aplikasi yang memenuhi syarat berbagi ruang sisa.",
    preview_taskbar: "Taskbar",
    preview_pinned_badge: "Disematkan",
    preview_preview_badge: "Pratinjau",
    preview_empty_need_pin: "Sematkan jendela di atas untuk mulai menata",
    preview_empty_no_remaining: "Tidak ada jendela sisa di layar ini",
    preview_managed_window: "Jendela Dikelola",
    btn_switch_side: "Tukar sisi",
    btn_unpin: "Lepas sematan",
    preview_choose_window_above: "Pilih jendela di atas untuk menyematkannya.",
    preview_drag_divider: "Seret pembatas untuk mengubah ukuran.",

    rules_title: "Aturan otomatis",
    rules_subtitle: "Sematkan jendela secara otomatis saat terbuka atau judulnya cocok.",
    rules_configured: "Daftar Aturan",
    rules_empty: "Belum ada aturan otomatis. Buat aturan baru di bawah atau dari tab Tata letak.",
    rules_priority_note: "Prioritas tertinggi di atas. Aturan pertama yang cocok per layar akan dipakai.",
    rules_toggle_tooltip: "Aktifkan atau nonaktifkan aturan ini",
    rules_enabled: "Aktif",
    rules_disabled: "Nonaktif",
    btn_edit: "Ubah",
    btn_move_up: "Naikkan",
    btn_move_down: "Turunkan",
    btn_confirm_delete: "Ya, hapus",
    btn_cancel: "Batal",
    btn_delete: "Hapus",
    rules_any_title: "Judul apa saja",
    rules_edit_title: "Ubah aturan",
    rules_create_title: "Buat aturan",
    rules_fill_from_open: "Isi dari jendela terbuka:",
    rules_field_name: "Nama Aturan",
    rules_hint_name: "mis. Panggilan WhatsApp",
    rules_field_process: "Proses (.exe)",
    rules_hint_process: "mis. WhatsApp.exe",
    rules_field_title: "Judul Mengandung",
    rules_hint_title: "Opsional, mis. Call",
    rules_field_side_size: "Sisi & Ukuran",
    rules_checkbox_enabled: "Aturan aktif",
    btn_cancel_editing: "Batal ubah",
    btn_save_changes: "Simpan perubahan",
    btn_add_rule: "Tambah aturan",
    rules_err_process_required: "Nama file proses wajib diisi (misalnya WhatsApp.exe).",

    filter_title: "Filter jendela",
    filter_subtitle: "Pilih aplikasi mana yang ikut ditata otomatis di ruang sisa layar.",
    filter_mode_title: "Mode Penataan Ruang Sisa",
    filter_mode_ignored: "Tata semua jendela kecuali daftar Diabaikan",
    filter_mode_whitelist: "Tata hanya aplikasi di Daftar Putih",
    filter_list_whitelist: "Daftar Putih (Ikut Ditata di Ruang Sisa)",
    filter_list_ignored: "Daftar Diabaikan (Tidak Ikut Ditata Otomatis)",
    filter_hint_process: "Nama proses, mis. Taskmgr.exe",
    btn_add_process: "Tambah Proses",
    filter_quick_add: "Tambah cepat yang aktif:",
    filter_empty: "Daftar ini masih kosong. Tambahkan nama proses di atas.",
    btn_remove: "Hapus",

    hotkeys_title: "Pintasan",
    hotkeys_subtitle:
        "Rekam pintasan memakai Ctrl, Alt, atau Win + tombol lain. Tekan Escape untuk batal. Super berarti tombol Windows.",
    btn_record: "Rekam",
    btn_clear: "Kosongkan",
    hotkeys_press_prompt: "Tekan pintasan…",
    hotkeys_pending_unbound: "Menunggu diterapkan (Kosong)",
    hotkeys_unbound: "Tidak diatur",
    hotkeys_registered: "Terdaftar",
    hotkeys_failed_default: "Gagal didaftarkan",
    hotkeys_pending_apply: "Menunggu diterapkan",
    btn_apply_shortcuts: "Terapkan Pintasan",
    btn_reset_defaults: "Reset ke Bawaan",
    hotkeys_unavailable: "Pendaftaran pintasan tidak tersedia. Mulai ulang PinFlow.",
    hotkeys_all_registered: "Semua pintasan berhasil didaftarkan.",

    settings_title: "Pengaturan & bantuan",
    settings_subtitle: "Sesuaikan tampilan, startup, perilaku otomatis, dan konfigurasi.",
    settings_sec_appearance: "Tampilan & bahasa",
    settings_language: "Bahasa",
    settings_language_desc: "Pilih bahasa tampilan antarmuka.",
    settings_theme: "Tema",
    settings_theme_desc: "Pilih tema terang, gelap, atau ikuti mode warna Windows.",
    settings_sec_behavior: "Perilaku & startup",
    settings_startup: "Jalankan PinFlow saat Windows dimulai",
    settings_startup_desc: "Saat startup, PinFlow langsung berjalan di system tray.",
    settings_pause_fullscreen: "Jeda otomatis saat ada aplikasi layar penuh",
    settings_pause_fullscreen_desc:
        "Menangguhkan penataan otomatis sementara ketika video, presentasi, atau game fullscreen aktif.",
    settings_tile_without_pin: "Tata jendela meskipun belum ada yang disematkan",
    settings_tile_without_pin_desc:
        "Jika dimatikan, PinFlow tidak mengubah ukuran jendela di layar yang belum punya sematan.",
    settings_show_osd: "Tampilkan notifikasi singkat saat pintasan ditekan",
    settings_show_osd_desc:
        "Menampilkan toast singkat tanpa mencuri fokus saat pintasan global dipicu.",
    settings_sec_config: "Tata letak & konfigurasi",
    settings_config_file: "File konfigurasi",
    settings_app_actions: "Aplikasi",
    settings_app_actions_desc: "Muat ulang pengaturan dari disk atau tutup PinFlow sepenuhnya.",
    settings_on: "Aktif",
    settings_off: "Mati",
    settings_using_pinflow: "Cara Menggunakan PinFlow",
    btn_open_config_folder: "Buka folder konfigurasi",
    settings_restore_desc:
        "Pulihkan akan menjeda tata letak otomatis dan mengembalikan posisi serta status maximize jendela.",
    welcome_title: "Selamat datang di PinFlow",
    btn_get_started: "Mulai",

    guide_1: "Pilih layar, pilih jendela yang terbuka, lalu klik Sematkan.",
    guide_2:
        "Fokus memberi aplikasi aktif seluruh ruang sisa. Bagi membagi ruang sisa untuk semua aplikasi.",
    guide_3:
        "Buat aturan dapat menyematkan aplikasi secara otomatis saat proses dan judul cocok.",
    guide_4:
        "Lepas sematan menunda aturan otomatis untuk jendela tersebut sampai ditutup.",
    guide_5:
        "Pulihkan tata letak mengembalikan posisi jendela sebelumnya dan menjeda tata letak otomatis.",
    guide_6:
        "Menutup jendela ini tetap menjalankan PinFlow di system tray. Gunakan Opsi lainnya > Keluar dari PinFlow untuk berhenti.",

    tray_paused: "PinFlow: Dijeda",
    tray_paused_fullscreen: "PinFlow: Dijeda (aplikasi layar penuh aktif)",
    tray_active_none: "PinFlow: Aktif (Belum ada sematan)",
    tray_resume: "Lanjutkan Tata Letak",
    tray_pause: "Jeda Tata Letak",
    tray_arrange: "Tata jendela",
    tray_restore: "Pulihkan tata letak sebelumnya",
    tray_reenable_rules: "Aktifkan lagi aturan otomatis di layar terpilih",
    tray_swap_side: "Tukar Sisi Sematan",
    tray_unpin: "Lepas Sematan Aktif",
    tray_no_windows: "Tidak ada jendela yang memenuhi syarat",
    tray_pin_open_window: "Sematkan Jendela Terbuka",
    tray_open_settings: "Buka Pengaturan",
    tray_exit: "Keluar dari PinFlow",

    err_no_active_window: "Tidak ada jendela aktif untuk disematkan.",
    err_active_cannot_pin: "Jendela aktif tidak dapat disematkan.",
    err_resume_before_pin: "Lanjutkan tata letak otomatis sebelum menyematkan jendela.",
    err_window_closed: "Jendela yang dipilih sudah tidak terlihat atau ditutup.",
    err_display_disconnected: "Layar tempat jendela berada sudah terputus.",
    msg_side_updated: "Sisi sematan diperbarui.",
    msg_size_side_updated: "Ukuran dan sisi sematan diperbarui.",
    msg_rules_reenabled: "Aturan otomatis diaktifkan kembali untuk layar ini.",
    msg_windows_arranged: "Jendela ditata.",
    msg_unpinned:
        "Sematan dilepas. Aturan otomatis untuk jendela ini ditunda hingga jendela ditutup.",
    msg_window_pinned: "Jendela disematkan.",
    msg_paused: "Tata letak otomatis dijeda.",
    msg_resumed: "Tata letak otomatis dilanjutkan.",
    msg_restored: "Tata letak sebelumnya dipulihkan. Tata letak otomatis dijeda.",
    msg_some_arrange_failed: "Sebagian jendela tidak dapat ditata. Periksa pesan galat di atas.",
    msg_paused_fullscreen: "Tata letak otomatis dijeda saat aplikasi layar penuh aktif.",
};

pub fn tr(lang: Language) -> &'static Strings {
    match lang {
        Language::En => &EN,
        Language::Id => &ID,
    }
}

pub fn side_label(lang: Language, side: AnchorSide) -> &'static str {
    match (lang, side) {
        (Language::En, AnchorSide::Left) => "Left",
        (Language::En, AnchorSide::Right) => "Right",
        (Language::En, AnchorSide::Top) => "Top",
        (Language::En, AnchorSide::Bottom) => "Bottom",
        (Language::Id, AnchorSide::Left) => "Kiri",
        (Language::Id, AnchorSide::Right) => "Kanan",
        (Language::Id, AnchorSide::Top) => "Atas",
        (Language::Id, AnchorSide::Bottom) => "Bawah",
    }
}

pub fn remaining_mode_label(lang: Language, mode: RemainingMode) -> &'static str {
    match (lang, mode) {
        (Language::En, RemainingMode::Focus) => "Focus",
        (Language::En, RemainingMode::Split) => "Split",
        (Language::Id, RemainingMode::Focus) => "Fokus",
        (Language::Id, RemainingMode::Split) => "Bagi",
    }
}

pub fn manage_mode_label(lang: Language, mode: ManageMode) -> &'static str {
    match (lang, mode) {
        (Language::En, ManageMode::AllExceptIgnored) => "All except ignored",
        (Language::En, ManageMode::OnlyWhitelisted) => "Only whitelisted",
        (Language::Id, ManageMode::AllExceptIgnored) => "Semua kecuali diabaikan",
        (Language::Id, ManageMode::OnlyWhitelisted) => "Hanya daftar putih",
    }
}

pub fn theme_label(lang: Language, mode: ThemeMode) -> &'static str {
    match (lang, mode) {
        (Language::En, ThemeMode::Light) => "Light",
        (Language::En, ThemeMode::Dark) => "Dark",
        (Language::En, ThemeMode::System) => "Follow Windows",
        (Language::Id, ThemeMode::Light) => "Terang",
        (Language::Id, ThemeMode::Dark) => "Gelap",
        (Language::Id, ThemeMode::System) => "Ikuti Windows",
    }
}

pub fn pin_source_label(lang: Language, source: &PinSource) -> String {
    match (lang, source) {
        (Language::En, PinSource::Manual) => "Manual Pin".to_string(),
        (Language::En, PinSource::AutoRule(name)) => format!("Auto-Rule: {name}"),
        (Language::Id, PinSource::Manual) => "Sematan Manual".to_string(),
        (Language::Id, PinSource::AutoRule(name)) => format!("Aturan Otomatis: {name}"),
    }
}

pub fn hotkey_action_label(lang: Language, action: HotkeyAction) -> &'static str {
    match (lang, action) {
        (Language::En, HotkeyAction::PinLeft) => "Pin Active Window Left",
        (Language::En, HotkeyAction::PinRight) => "Pin Active Window Right",
        (Language::En, HotkeyAction::Unpin) => "Unpin Active Anchor",
        (Language::En, HotkeyAction::TogglePause) => "Pause / Resume Auto-Layout",
        (Language::En, HotkeyAction::Retile) => "Re-tile All Windows",
        (Language::Id, HotkeyAction::PinLeft) => "Sematkan Jendela Aktif ke Kiri",
        (Language::Id, HotkeyAction::PinRight) => "Sematkan Jendela Aktif ke Kanan",
        (Language::Id, HotkeyAction::Unpin) => "Lepas Sematan Aktif",
        (Language::Id, HotkeyAction::TogglePause) => "Jeda / Lanjutkan Tata Letak",
        (Language::Id, HotkeyAction::Retile) => "Tata Ulang Semua Jendela",
    }
}

impl Strings {
    pub fn nav_rules(&self, lang: Language, count: usize) -> String {
        match lang {
            Language::En => format!("Auto rules ({count})"),
            Language::Id => format!("Aturan otomatis ({count})"),
        }
    }

    pub fn suspended_rules_banner(&self, lang: Language, count: usize) -> String {
        match lang {
            Language::En => format!("Auto rules suspended for {count} window(s) on this display."),
            Language::Id => format!("Aturan otomatis ditunda untuk {count} jendela di layar ini."),
        }
    }

    pub fn shortcut_failures_banner(&self, lang: Language, failures: usize) -> String {
        match lang {
            Language::En => format!(
                "{failures} shortcut(s) could not be registered. Check the status beside each shortcut."
            ),
            Language::Id => format!(
                "{failures} pintasan gagal didaftarkan. Periksa status di samping masing-masing pintasan."
            ),
        }
    }

    pub fn rule_matches_note(&self, lang: Language, matches: usize, process: &str, title: Option<&str>) -> String {
        match lang {
            Language::En => {
                let cond = title
                    .map(|t| format!(" and a title containing \"{t}\""))
                    .unwrap_or_default();
                format!("Matches {matches} open window(s). Requires process {process}{cond}")
            }
            Language::Id => {
                let cond = title
                    .map(|t| format!(" dan judul mengandung \"{t}\""))
                    .unwrap_or_default();
                format!("Cocok dengan {matches} jendela terbuka. Syarat proses {process}{cond}")
            }
        }
    }

    pub fn monitoring_status(&self, lang: Language, windows: usize, monitors: usize) -> String {
        match lang {
            Language::En => format!("Monitoring {windows} windows on {monitors} displays"),
            Language::Id => format!("Memantau {windows} jendela di {monitors} layar"),
        }
    }

    pub fn pinned_status(&self, lang: Language, title: &str) -> String {
        match lang {
            Language::En => format!("Pinned {title}"),
            Language::Id => format!("Disematkan: {title}"),
        }
    }

    pub fn tray_active_pinned(&self, lang: Language, side: AnchorSide, pct: u8, proc_name: &str) -> String {
        let side_txt = side_label(lang, side);
        match lang {
            Language::En => format!("PinFlow: Active ({side_txt} {pct}% - {proc_name})"),
            Language::Id => format!("PinFlow: Aktif ({side_txt} {pct}% - {proc_name})"),
        }
    }
}
