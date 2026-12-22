mod backend;

use backend::{AndroidInstance, BadgeKind, WaydroidStatus};
use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, div,
    linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba, size,
};
use gpui_platform::application;
use std::path::PathBuf;

// Theme palette matching the NanoDroid mockup
const BG_ROOT: u32 = 0x0f1120;
const BG_SIDEBAR: u32 = 0x16182c;
const BG_SURFACE: u32 = 0x1b1e36;
const BG_SURFACE_ALT: u32 = 0x202440;
const BG_CARD_HOVER: u32 = 0x242848;
const BORDER_SUBTLE: u32 = 0x2a2f52;
const BORDER_SELECTED: u32 = 0x3b82f6;

const TEXT_PRIMARY: u32 = 0xf1f5f9;
const TEXT_SECONDARY: u32 = 0x94a3b8;
const TEXT_MUTED: u32 = 0x64748b;

const ACCENT_INDIGO: u32 = 0x5b5bf0;
const ACCENT_PURPLE: u32 = 0x7c3aed;
const ACCENT_GREEN: u32 = 0x22c55e;
const ACCENT_GREEN_HOVER: u32 = 0x16a34a;
const ACCENT_GREEN_DIM: u32 = 0x143326;
const ACCENT_CYAN: u32 = 0x38bdf8;
const ACCENT_YELLOW: u32 = 0xfacc15;
const BTN_MOUNT: u32 = 0x363b5e;
const BTN_MOUNT_HOVER: u32 = 0x464d78;
const BTN_CONNECT: u32 = 0x283254;
const BTN_CONNECT_HOVER: u32 = 0x35436e;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Home,
    Images,
    Settings,
    Adb,
    About,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImageFilter {
    All,
    Official,
    Popular,
}

struct NanoDroidApp {
    active_tab: NavTab,
    filter: ImageFilter,
    instances: Vec<AndroidInstance>,
    selected_id: String,
    menu_open_id: Option<String>,
    show_new_modal: bool,
    new_instance_name: String,
    new_instance_version: String,

    wdroid_path: String,
    adb_path: String,
    window_size: String,
    custom_adb_serial: String,
    adb_devices: Vec<String>,

    waydroid_status: WaydroidStatus,
    status_message: SharedString,
    status_is_error: bool,
    active_pid: Option<u32>,
}

impl NanoDroidApp {
    fn new() -> Self {
        let instances = backend::discover_instances();
        let selected_id = instances
            .first()
            .map(|i| i.id.clone())
            .unwrap_or_default();
        let waydroid_status = backend::query_waydroid_status();
        let status_message = if waydroid_status.images_path.is_some() {
            format!(
                "Ready · Waydroid {} · Images: {}",
                waydroid_status.session,
                waydroid_status
                    .images_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            )
            .into()
        } else {
            "Ready · No Waydroid images detected yet".into()
        };

        let wdroid_path = backend::find_wdroid_bin("")
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let adb_path = backend::find_adb_bin("")
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        Self {
            active_tab: NavTab::Home,
            filter: ImageFilter::All,
            instances,
            selected_id,
            menu_open_id: None,
            show_new_modal: false,
            new_instance_name: "Custom Android".into(),
            new_instance_version: "14.0".into(),
            wdroid_path,
            adb_path,
            window_size: "490x896".into(),
            custom_adb_serial: "192.168.240.112:5555".into(),
            adb_devices: Vec::new(),
            waydroid_status,
            status_message,
            status_is_error: false,
            active_pid: None,
        }
    }

    fn set_status(&mut self, msg: impl Into<SharedString>, is_error: bool, cx: &mut Context<Self>) {
        self.status_message = msg.into();
        self.status_is_error = is_error;
        cx.notify();
    }

    fn refresh_status(&mut self, cx: &mut Context<Self>) {
        self.waydroid_status = backend::query_waydroid_status();
        if let Ok(devs) = backend::list_adb_devices(&self.adb_path) {
            self.adb_devices = devs;
        }
        cx.notify();
    }

    fn on_play(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_id = id.clone();
        let Some(inst) = self.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };

        let wdroid_cfg = self.wdroid_path.clone();
        let size_cfg = self.window_size.clone();
        match backend::launch_with_wdroid(&inst, &wdroid_cfg, &size_cfg) {
            Ok((pid, msg)) => {
                self.active_pid = Some(pid);
                for item in &mut self.instances {
                    item.is_running = item.id == id;
                }
                self.set_status(msg, false, cx);
            }
            Err(err) => {
                self.set_status(err, true, cx);
            }
        }
    }

    fn on_mount(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_id = id.clone();
        let Some(inst) = self.instances.iter().find(|i| i.id == id).cloned() else {
            return;
        };

        if let Some(mounted) = inst.mounted_path.clone() {
            match backend::unmount_instance_fs(&mounted) {
                Ok(msg) => {
                    if let Some(item) = self.instances.iter_mut().find(|i| i.id == id) {
                        item.mounted_path = None;
                    }
                    self.set_status(msg, false, cx);
                }
                Err(err) => self.set_status(err, true, cx),
            }
            return;
        }

        match backend::mount_instance_fs(&inst) {
            Ok((path, msg)) => {
                if let Some(item) = self.instances.iter_mut().find(|i| i.id == id) {
                    if path.to_string_lossy().contains("NanoDroid/mounts") {
                        item.mounted_path = Some(path);
                    }
                }
                self.set_status(msg, false, cx);
            }
            Err(err) => self.set_status(err, true, cx),
        }
    }

    fn on_connect_adb(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_id = id;
        let adb_cfg = self.adb_path.clone();
        let serial = self.waydroid_status.ip_address.clone();
        match backend::connect_adb(&adb_cfg, serial.as_deref()) {
            Ok(msg) => {
                self.refresh_status(cx);
                self.set_status(msg, false, cx);
            }
            Err(err) => {
                self.set_status(err, true, cx);
            }
        }
    }

    fn on_add_instance(&mut self, cx: &mut Context<Self>) {
        let count = self.instances.iter().filter(|i| i.is_custom).count() + 1;
        let id = format!("custom-instance-{count}");
        let name = if self.new_instance_name.trim().is_empty() {
            format!("Custom Android #{count}")
        } else {
            self.new_instance_name.trim().to_string()
        };
        let default_img = self.waydroid_status.images_path.clone();
        self.instances.push(AndroidInstance {
            id: id.clone(),
            name: name.clone(),
            description: "Custom Waydroid instance.".into(),
            version: self.new_instance_version.clone(),
            size_label: "Custom".into(),
            badge: Some(BadgeKind::Custom),
            popular: false,
            images_path: default_img,
            icon_color: 0x2563eb,
            icon_accent: 0x60a5fa,
            icon_label: format!("{count}"),
            is_installed: false,
            mounted_path: None,
            is_running: false,
            is_custom: true,
        });
        self.selected_id = id;
        self.show_new_modal = false;
        self.set_status(format!("Created instance \"{name}\""), false, cx);
    }

    fn on_stop_waydroid(&mut self, cx: &mut Context<Self>) {
        match backend::stop_waydroid_session() {
            Ok(msg) => {
                for item in &mut self.instances {
                    item.is_running = false;
                }
                self.active_pid = None;
                self.refresh_status(cx);
                self.set_status(msg, false, cx);
            }
            Err(err) => self.set_status(err, true, cx),
        }
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(220.0))
            .h_full()
            .flex()
            .flex_col()
            .justify_between()
            .bg(rgb(BG_SIDEBAR))
            .border_r_1()
            .border_color(rgb(BORDER_SUBTLE))
            .px_4()
            .py_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    // Brand header
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .px_1()
                            .child(android_logo_small())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("NanoDroid"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child("Lightweight Waydroid Manager"),
                                    ),
                            ),
                    )
                    // Navigation items
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(self.nav_button("nav-home", "Home", "⌂", NavTab::Home, cx))
                            .child(self.nav_button("nav-images", "Images", "▣", NavTab::Images, cx))
                            .child(self.nav_button("nav-settings", "Settings", "⚙", NavTab::Settings, cx))
                            .child(self.nav_button("nav-adb", "ADB", "◈", NavTab::Adb, cx))
                            .child(self.nav_button("nav-about", "About", "ℹ", NavTab::About, cx)),
                    ),
            )
            // Bottom tagline card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .p_4()
                    .rounded(px(12.0))
                    .bg(rgb(0x181b30))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .child(
                        div()
                            .text_xl()
                            .text_color(rgb(0x818cf8))
                            .child("✦"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Android,"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("without the weight."),
                    )
                    .child(
                        div()
                            .mt_2()
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .bg(rgb(ACCENT_GREEN_DIM))
                            .border_1()
                            .border_color(rgb(0x1f5c3e))
                            .text_xs()
                            .text_color(rgb(0x4ade80))
                            .child("● Powered by Waydroid"),
                    ),
            )
    }

    fn nav_button(
        &self,
        id: &'static str,
        label: &'static str,
        glyph: &'static str,
        tab: NavTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.active_tab == tab;
        let el = div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded(px(10.0))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.active_tab = tab;
                if tab == NavTab::Adb || tab == NavTab::About {
                    this.refresh_status(cx);
                } else {
                    cx.notify();
                }
            }));

        let el = if active {
            el.bg(linear_gradient(
                90.0,
                linear_color_stop(rgb(ACCENT_INDIGO), 0.0),
                linear_color_stop(rgb(0x6d5efc), 1.0),
            ))
            .text_color(rgb(0xffffff))
            .font_weight(gpui::FontWeight::SEMIBOLD)
        } else {
            el.text_color(rgb(TEXT_SECONDARY))
                .hover(|s| s.bg(rgb(BG_SURFACE_ALT)).text_color(rgb(TEXT_PRIMARY)))
        };

        el.child(div().text_base().child(glyph))
            .child(div().text_sm().child(label))
    }

    fn render_hero_banner(&self) -> impl IntoElement {
        div()
            .relative()
            .w_full()
            .h(px(108.0))
            .rounded(px(14.0))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(0x3b3f7a))
            .bg(linear_gradient(
                115.0,
                linear_color_stop(rgb(0x1e2559), 0.0),
                linear_color_stop(rgb(0x4c2b8a), 1.0),
            ))
            .px_6()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_5()
                    .child(
                        div()
                            .text_3xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(ACCENT_YELLOW))
                            .child("⚡"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Fast. Lightweight. Powerful."),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0xcbd5e1))
                                    .child("Run Android on Linux with minimal resources."),
                            ),
                    ),
            )
            // Stylized peeking Android mascot head on the right
            .child(android_hero_peek())
    }

    fn render_download_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .rounded(px(12.0))
            .bg(rgb(BG_SURFACE))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .px_5()
            .py_3()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .text_xl()
                            .text_color(rgb(0xcbd5e1))
                            .child("⬇"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Download Android Images"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .child("Get official and custom Android images for Waydroid."),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(self.filter_pill("flt-all", "Browse All", ImageFilter::All, cx))
                    .child(self.filter_pill("flt-off", "Official", ImageFilter::Official, cx))
                    .child(self.filter_pill("flt-pop", "★ Popular", ImageFilter::Popular, cx)),
            )
    }

    fn filter_pill(
        &self,
        id: &'static str,
        label: &'static str,
        filter: ImageFilter,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.filter == filter;
        div()
            .id(id)
            .px_3()
            .py_1()
            .rounded_full()
            .cursor_pointer()
            .border_1()
            .border_color(if active {
                rgb(ACCENT_INDIGO)
            } else {
                rgb(0x3a4068)
            })
            .bg(if active {
                rgb(ACCENT_INDIGO)
            } else {
                rgb(0x252946)
            })
            .text_xs()
            .text_color(rgb(TEXT_PRIMARY))
            .hover(|s| s.bg(rgb(0x343a62)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.filter = filter;
                cx.notify();
            }))
            .child(label)
    }

    fn render_device_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let filtered: Vec<AndroidInstance> = self
            .instances
            .iter()
            .filter(|i| match self.filter {
                ImageFilter::All => true,
                ImageFilter::Official => i.badge == Some(BadgeKind::Official),
                ImageFilter::Popular => i.popular,
            })
            .cloned()
            .collect();

        let mut list_col = div().flex().flex_col().gap_2();
        for inst in filtered {
            list_col = list_col.child(self.render_device_row(inst, cx));
        }

        div()
            .w_full()
            .rounded(px(14.0))
            .bg(rgb(BG_SURFACE))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            // Section header
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(div().text_base().text_color(rgb(TEXT_PRIMARY)).child("▯"))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Your Android Devices"),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-new-instance")
                            .px_4()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(rgb(ACCENT_INDIGO))
                            .hover(|s| s.bg(rgb(0x6b6bf7)))
                            .cursor_pointer()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_new_modal = !this.show_new_modal;
                                cx.notify();
                            }))
                            .child("+ New Instance"),
                    ),
            )
            // Optional inline new-instance creator
            .when(self.show_new_modal, |this| {
                this.child(
                    div()
                        .rounded(px(10.0))
                        .bg(rgb(BG_SURFACE_ALT))
                        .border_1()
                        .border_color(rgb(ACCENT_INDIGO))
                        .p_3()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_SECONDARY))
                                .child("Create a new Waydroid instance entry linked to your configured images directory."),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .child(
                                    div()
                                        .id("btn-cancel-new")
                                        .px_3()
                                        .py_1()
                                        .rounded(px(6.0))
                                        .bg(rgb(BTN_MOUNT))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_new_modal = false;
                                            cx.notify();
                                        }))
                                        .child("Cancel"),
                                )
                                .child(
                                    div()
                                        .id("btn-confirm-new")
                                        .px_3()
                                        .py_1()
                                        .rounded(px(6.0))
                                        .bg(rgb(ACCENT_GREEN))
                                        .hover(|s| s.bg(rgb(ACCENT_GREEN_HOVER)))
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xffffff))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.on_add_instance(cx);
                                        }))
                                        .child("Add Instance"),
                                ),
                        ),
                )
            })
            .child(list_col)
    }

    fn render_device_row(&self, inst: AndroidInstance, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected_id == inst.id;
        let id_row = inst.id.clone();
        let id_play = inst.id.clone();
        let id_mount = inst.id.clone();
        let id_adb = inst.id.clone();
        let id_menu = inst.id.clone();
        let menu_open = self.menu_open_id.as_deref() == Some(inst.id.as_str());

        let is_mounted = inst.mounted_path.is_some();
        let mount_label = if is_mounted { "Unmount" } else { "Mount" };
        let play_label = if inst.is_running { "Running" } else { "Play" };

        let row_id = SharedString::from(format!("row-{}", inst.id));
        let play_id = SharedString::from(format!("play-{}", inst.id));
        let mount_id = SharedString::from(format!("mount-{}", inst.id));
        let adb_id = SharedString::from(format!("adb-{}", inst.id));
        let menu_id = SharedString::from(format!("menu-{}", inst.id));

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id(row_id)
                    .w_full()
                    .px_4()
                    .py_3()
                    .rounded(px(12.0))
                    .bg(if selected {
                        rgb(0x1e2445)
                    } else {
                        rgb(BG_SURFACE_ALT)
                    })
                    .border_1()
                    .border_color(if selected {
                        rgb(BORDER_SELECTED)
                    } else {
                        rgb(BORDER_SUBTLE)
                    })
                    .hover(|s| s.bg(rgb(BG_CARD_HOVER)))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_id = id_row.clone();
                        cx.notify();
                    }))
                    // Left: icon + metadata
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .size(px(50.0))
                                    .rounded(px(12.0))
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(rgb(inst.icon_color), 0.0),
                                        linear_color_stop(rgb(inst.icon_accent), 1.0),
                                    ))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child(inst.icon_label.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child(inst.name.clone()),
                                            )
                                            .when_some(inst.badge.clone(), |this, badge| {
                                                let (label, bg, fg) = match badge {
                                                    BadgeKind::Official => {
                                                        ("Official", 0x16a34a, 0xffffff)
                                                    }
                                                    BadgeKind::Custom => {
                                                        ("Custom", 0x4f46e5, 0xffffff)
                                                    }
                                                    BadgeKind::Installed => {
                                                        ("Installed", 0x0d9488, 0xffffff)
                                                    }
                                                };
                                                this.child(
                                                    div()
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_full()
                                                        .bg(rgb(bg))
                                                        .text_xs()
                                                        .text_color(rgb(fg))
                                                        .child(label),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_SECONDARY))
                                            .child(inst.description.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(format!(
                                                "⛁ Image Size: {}  ·  Version: {}{}",
                                                inst.size_label,
                                                inst.version,
                                                if inst.is_installed {
                                                    "  ·  Installed"
                                                } else {
                                                    ""
                                                }
                                            )),
                                    ),
                            ),
                    )
                    // Right: Play, Mount, Connect, Menu
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id(play_id)
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(rgb(ACCENT_GREEN))
                                    .hover(|s| s.bg(rgb(ACCENT_GREEN_HOVER)))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.on_play(id_play.clone(), cx);
                                    }))
                                    .child("▶")
                                    .child(play_label),
                            )
                            .child(
                                div()
                                    .id(mount_id)
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(if is_mounted {
                                        rgb(0x475569)
                                    } else {
                                        rgb(BTN_MOUNT)
                                    })
                                    .hover(|s| s.bg(rgb(BTN_MOUNT_HOVER)))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.on_mount(id_mount.clone(), cx);
                                    }))
                                    .child("📁")
                                    .child(mount_label),
                            )
                            .child(
                                div()
                                    .id(adb_id)
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(rgb(BTN_CONNECT))
                                    .hover(|s| s.bg(rgb(BTN_CONNECT_HOVER)))
                                    .border_1()
                                    .border_color(rgb(0x36446e))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.on_connect_adb(id_adb.clone(), cx);
                                    }))
                                    .child(div().text_color(rgb(ACCENT_CYAN)).child("☍"))
                                    .child("Connect"),
                            )
                            .child(
                                div()
                                    .id(menu_id)
                                    .px_2()
                                    .py_2()
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .text_base()
                                    .text_color(rgb(TEXT_SECONDARY))
                                    .hover(|s| s.bg(rgb(BTN_MOUNT)).text_color(rgb(TEXT_PRIMARY)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.menu_open_id.as_deref() == Some(id_menu.as_str()) {
                                            this.menu_open_id = None;
                                        } else {
                                            this.menu_open_id = Some(id_menu.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child("⋮"),
                            ),
                    ),
            )
            // Optional inline row menu
            .when(menu_open, |this| {
                let id_rm = inst.id.clone();
                let is_custom = inst.is_custom;
                this.child(
                    div()
                        .w_full()
                        .px_4()
                        .py_2()
                        .rounded(px(8.0))
                        .bg(rgb(0x16192f))
                        .border_1()
                        .border_color(rgb(BORDER_SUBTLE))
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap_2()
                        .child(
                            div()
                                .id(SharedString::from(format!("stop-{}", inst.id)))
                                .px_3()
                                .py_1()
                                .rounded(px(6.0))
                                .bg(rgb(0x3f1d2e))
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(0xfda4af))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.menu_open_id = None;
                                    this.on_stop_waydroid(cx);
                                }))
                                .child("Stop Waydroid Session"),
                        )
                        .when(is_custom, |row| {
                            row.child(
                                div()
                                    .id(SharedString::from(format!("del-{}", inst.id)))
                                    .px_3()
                                    .py_1()
                                    .rounded(px(6.0))
                                    .bg(rgb(0x450a0a))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(rgb(0xfca5a5))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.instances.retain(|i| i.id != id_rm);
                                        this.menu_open_id = None;
                                        this.set_status("Removed custom instance", false, cx);
                                    }))
                                    .child("Remove"),
                            )
                        }),
                )
            })
    }

    fn render_feature_cards(&self) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .flex_row()
            .gap_3()
            .child(feature_card(
                "▤",
                0x22c55e,
                "Low Resource Usage",
                "Minimal RAM & CPU",
                0x133329,
                0x22c55e,
            ))
            .child(feature_card(
                "🚀",
                0xa855f7,
                "Instant Launch",
                "Start in seconds",
                0x291a45,
                0xa855f7,
            ))
            .child(feature_card(
                "🧩",
                0x3b82f6,
                "Flexible Access",
                "File access & ADB support",
                0x16284a,
                0x38bdf8,
            ))
    }

    fn render_images_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let img_dir = self
            .waydroid_status
            .images_path
            .clone()
            .unwrap_or_else(|| PathBuf::from("/usr/share/waydroid-extra/images"));
        let sys_exists = img_dir.join("system.img").exists();
        let ven_exists = img_dir.join("vendor.img").exists();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child("Waydroid Images"),
            )
            .child(
                div()
                    .p_5()
                    .rounded(px(12.0))
                    .bg(rgb(BG_SURFACE))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(format!("Configured Path: {}", img_dir.display())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if sys_exists {
                                rgb(0x4ade80)
                            } else {
                                rgb(0xf87171)
                            })
                            .child(format!(
                                "system.img: {}",
                                if sys_exists { "Found" } else { "Missing" }
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if ven_exists {
                                rgb(0x4ade80)
                            } else {
                                rgb(0xf87171)
                            })
                            .child(format!(
                                "vendor.img: {}",
                                if ven_exists { "Found" } else { "Missing" }
                            )),
                    )
                    .child(
                        div()
                            .mt_2()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-rescan-images")
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(rgb(ACCENT_INDIGO))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.instances = backend::discover_instances();
                                        this.refresh_status(cx);
                                        this.set_status("Rescanned Waydroid images", false, cx);
                                    }))
                                    .child("Rescan Images"),
                            ),
                    ),
            )
    }

    fn render_settings_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child("Settings"),
            )
            .child(setting_row("wdroid Binary", &self.wdroid_path))
            .child(setting_row("ADB Binary", &self.adb_path))
            .child(setting_row("Default Window Size", &self.window_size))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        div()
                            .id("btn-size-phone")
                            .px_3()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(if self.window_size == "490x896" {
                                rgb(ACCENT_INDIGO)
                            } else {
                                rgb(BTN_MOUNT)
                            })
                            .cursor_pointer()
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.window_size = "490x896".into();
                                this.set_status("Window size set to 490x896 (Phone)", false, cx);
                            }))
                            .child("Phone (490x896)"),
                    )
                    .child(
                        div()
                            .id("btn-size-land")
                            .px_3()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(if self.window_size == "896x490" {
                                rgb(ACCENT_INDIGO)
                            } else {
                                rgb(BTN_MOUNT)
                            })
                            .cursor_pointer()
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.window_size = "896x490".into();
                                this.set_status("Window size set to 896x490 (Landscape)", false, cx);
                            }))
                            .child("Landscape (896x490)"),
                    )
                    .child(
                        div()
                            .id("btn-size-tablet")
                            .px_3()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(if self.window_size == "1024x768" {
                                rgb(ACCENT_INDIGO)
                            } else {
                                rgb(BTN_MOUNT)
                            })
                            .cursor_pointer()
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.window_size = "1024x768".into();
                                this.set_status("Window size set to 1024x768 (Tablet)", false, cx);
                            }))
                            .child("Tablet (1024x768)"),
                    ),
            )
    }

    fn render_adb_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut dev_col = div().flex().flex_col().gap_1();
        if self.adb_devices.is_empty() {
            dev_col = dev_col.child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .child("No ADB devices connected yet."),
            );
        } else {
            for d in &self.adb_devices {
                dev_col = dev_col.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0x4ade80))
                        .child(d.clone()),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child("ADB Connection Manager"),
            )
            .child(
                div()
                    .p_5()
                    .rounded(px(12.0))
                    .bg(rgb(BG_SURFACE))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child(format!(
                                "Waydroid IP: {}",
                                self.waydroid_status
                                    .ip_address
                                    .as_deref()
                                    .unwrap_or("Not running / unavailable")
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-adb-connect-main")
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(rgb(ACCENT_INDIGO))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let id = this.selected_id.clone();
                                        this.on_connect_adb(id, cx);
                                    }))
                                    .child("Connect Waydroid ADB"),
                            )
                            .child(
                                div()
                                    .id("btn-adb-refresh")
                                    .px_4()
                                    .py_2()
                                    .rounded(px(8.0))
                                    .bg(rgb(BTN_MOUNT))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_status(cx);
                                        this.set_status("Refreshed ADB device list", false, cx);
                                    }))
                                    .child("Refresh"),
                            ),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Connected Devices:"),
                    )
                    .child(dev_col),
            )
    }

    fn render_about_view(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(TEXT_PRIMARY))
                    .child("About NanoDroid"),
            )
            .child(
                div()
                    .p_5()
                    .rounded(px(12.0))
                    .bg(rgb(BG_SURFACE))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("NanoDroid v0.1.0 — Lightweight Waydroid Manager"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_SECONDARY))
                            .child("Built with GPUI (Zed's GPU-accelerated Rust UI framework) and powered by wdroid + Waydroid."),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "Session: {}  ·  Container: {}  ·  Vendor: {}",
                                self.waydroid_status.session,
                                self.waydroid_status.container,
                                self.waydroid_status.vendor_type
                            )),
                    ),
            )
    }
}

impl Render for NanoDroidApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main_content = match self.active_tab {
            NavTab::Home => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.render_hero_banner())
                .child(self.render_download_bar(cx))
                .child(self.render_device_list(cx))
                .child(self.render_feature_cards())
                .into_any_element(),
            NavTab::Images => self.render_images_view(cx).into_any_element(),
            NavTab::Settings => self.render_settings_view(cx).into_any_element(),
            NavTab::Adb => self.render_adb_view(cx).into_any_element(),
            NavTab::About => self.render_about_view().into_any_element(),
        };

        div()
            .size_full()
            .bg(rgb(BG_ROOT))
            .text_color(rgb(TEXT_PRIMARY))
            .flex()
            .flex_row()
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .p_5()
                    .gap_3()
                    .child(main_content)
                    // Status bar
                    .child(
                        div()
                            .w_full()
                            .px_4()
                            .py_2()
                            .rounded(px(8.0))
                            .bg(if self.status_is_error {
                                rgb(0x3b1822)
                            } else {
                                rgb(0x16192c)
                            })
                            .border_1()
                            .border_color(if self.status_is_error {
                                rgb(0x991b1b)
                            } else {
                                rgb(BORDER_SUBTLE)
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if self.status_is_error {
                                        rgb(0xfca5a5)
                                    } else {
                                        rgb(TEXT_SECONDARY)
                                    })
                                    .child(self.status_message.clone()),
                            )
                            .when_some(self.active_pid, |this, pid| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0x4ade80))
                                        .child(format!("wdroid PID {pid}")),
                                )
                            }),
                    ),
            )
    }
}

fn android_logo_small() -> impl IntoElement {
    div()
        .relative()
        .size(px(36.0))
        .rounded(px(10.0))
        .bg(rgb(0x132b24))
        .border_1()
        .border_color(rgb(0x22c55e))
        .flex()
        .items_center()
        .justify_center()
        .text_xl()
        .text_color(rgb(0x4ade80))
        .child("🤖")
}

fn android_hero_peek() -> impl IntoElement {
    div()
        .relative()
        .w(px(140.0))
        .h(px(100.0))
        .flex()
        .items_end()
        .justify_center()
        .child(
            div()
                .w(px(120.0))
                .h(px(74.0))
                .rounded_t(px(60.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgb(0x4ade80), 0.0),
                    linear_color_stop(rgb(0x16a34a), 1.0),
                ))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_6()
                .child(div().size(px(10.0)).rounded_full().bg(rgb(0x0f172a)))
                .child(div().size(px(10.0)).rounded_full().bg(rgb(0x0f172a))),
        )
}

fn feature_card(
    icon: &'static str,
    icon_color: u32,
    title: &'static str,
    subtitle: &'static str,
    accent_bg: u32,
    accent_bar: u32,
) -> impl IntoElement {
    div()
        .flex_1()
        .h(px(64.0))
        .rounded(px(12.0))
        .bg(rgb(BG_SURFACE))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
        .px_4()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .size(px(36.0))
                        .rounded(px(10.0))
                        .bg(rgb(accent_bg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_base()
                        .text_color(rgb(icon_color))
                        .child(icon),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_SECONDARY))
                                .child(subtitle),
                        ),
                ),
        )
        // Mini visual sparkline / accent bar
        .child(
            div()
                .flex()
                .flex_row()
                .items_end()
                .gap_1()
                .child(div().w(px(4.0)).h(px(10.0)).rounded(px(2.0)).bg(rgba((accent_bar << 8) | 0x66)))
                .child(div().w(px(4.0)).h(px(18.0)).rounded(px(2.0)).bg(rgba((accent_bar << 8) | 0x99)))
                .child(div().w(px(4.0)).h(px(13.0)).rounded(px(2.0)).bg(rgba((accent_bar << 8) | 0x88)))
                .child(div().w(px(4.0)).h(px(26.0)).rounded(px(2.0)).bg(rgb(accent_bar)))
                .child(div().w(px(4.0)).h(px(20.0)).rounded(px(2.0)).bg(rgba((accent_bar << 8) | 0xbb))),
        )
}

fn setting_row(label: &'static str, value: &str) -> impl IntoElement {
    div()
        .w_full()
        .px_4()
        .py_3()
        .rounded(px(10.0))
        .bg(rgb(BG_SURFACE))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(rgb(TEXT_PRIMARY))
                .child(label),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(TEXT_SECONDARY))
                .child(if value.is_empty() {
                    "(auto-detect)".to_string()
                } else {
                    value.to_string()
                }),
        )
}

fn main() {
    application().run(|cx: &mut App| {
        eprintln!("[nanodroid] GPUI application started");
        let bounds = Bounds::centered(None, size(px(1160.0), px(740.0)), cx);
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("NanoDroid — Lightweight Waydroid Manager".into()),
                    ..Default::default()
                }),
                show: true,
                focus: true,
                app_id: Some("nanodroid".into()),
                ..Default::default()
            },
            |_, cx| {
                eprintln!("[nanodroid] creating NanoDroidApp view");
                cx.new(|_| NanoDroidApp::new())
            },
        );
        cx.spawn(async move |_| match result.await {
            Ok(_) => eprintln!("[nanodroid] window opened successfully"),
            Err(err) => eprintln!("[nanodroid] FAILED to open window: {err:#}"),
        })
        .detach();
        cx.activate(true);
    });
}
