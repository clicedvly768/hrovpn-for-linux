use crate::auth::{extract_subscription_from_text, open_in_browser, HIROVPN_ACCOUNT_URL, HIROVPN_LOGIN_URL};
use crate::i18n::{format_bytes, Tr};
use crate::logger::MAX_UI_LOG_LINES;
use crate::ping::ping_server;
use crate::settings::{load_settings, save_settings};
use crate::subscription::fetch_subscription;
use crate::system_proxy::{disable_system_proxy, set_system_proxy};
use crate::tray::TrayManager;
use crate::types::{
    AppConfig, DeviceItem, Language, ServerNode, SubscriptionData, SubscriptionPlan, UiEvent,
    VpnStatus,
};
use crate::xray::XrayManager;
use adw::prelude::*;
use gtk4::gio;
use log::{debug, error, info, warn};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

struct AppState {
    config: AppConfig,
    servers: Vec<ServerNode>,
    status: VpnStatus,
    active_run_id: Option<u64>,
    xray: XrayManager,
    selected_node: Option<ServerNode>,
    sub_data: Option<SubscriptionData>,
    tray: TrayManager,
    is_fetching_sub: bool,
    pending_pings: usize,
}

#[derive(Clone)]
struct StatusWidgets {
    app: adw::Application,
    status_badge: gtk4::Label,
    hero_icon: gtk4::Image,
    hero_status_title: gtk4::Label,
    hero_status_desc: gtk4::Label,
    connect_spinner: gtk4::Spinner,
    connect_btn_label: gtk4::Label,
    connect_btn: gtk4::Button,
}

fn render_status_ui(
    status: &VpnStatus,
    selected_node_name: Option<&str>,
    tr: &Tr,
    w: &StatusWidgets,
    tray: &TrayManager,
) {
    let srv_name = selected_node_name.unwrap_or("Server");
    match status {
        VpnStatus::Disconnected => {
            tray.set_status(false);
            w.status_badge.set_label(tr.status_disconnected());
            w.status_badge.set_css_classes(&["caption", "dim-label"]);

            w.hero_icon
                .set_icon_name(Some("app.hirovpn.client-disconnected-symbolic"));
            w.hero_icon.set_css_classes(&["error"]);

            w.hero_status_title.set_label(tr.hero_ready());
            w.hero_status_desc.set_label(tr.hero_ready_desc());

            w.connect_spinner.set_visible(false);
            w.connect_spinner.set_spinning(false);

            w.connect_btn_label.set_label(tr.btn_connect());
            w.connect_btn
                .set_css_classes(&["pill", "suggested-action"]);
            w.connect_btn.set_sensitive(true);
        }
        VpnStatus::Connecting => {
            w.status_badge.set_label(tr.status_connecting());
            w.status_badge.set_css_classes(&["caption", "accent"]);

            w.hero_status_title.set_label(tr.hero_connecting());
            w.hero_status_desc.set_label(tr.hero_connecting_desc());

            w.connect_spinner.set_visible(true);
            w.connect_spinner.set_spinning(true);

            w.connect_btn_label.set_label(tr.status_connecting());
            w.connect_btn.set_sensitive(false);
        }
        VpnStatus::Connected => {
            tray.set_status(true);
            w.status_badge.set_label(tr.status_connected());
            w.status_badge.set_css_classes(&["caption", "success"]);

            w.hero_icon
                .set_icon_name(Some("app.hirovpn.client-connected-symbolic"));
            w.hero_icon.set_css_classes(&["success"]);

            w.hero_status_title.set_label(tr.hero_connected());
            w.hero_status_desc
                .set_label(&tr.hero_connected_desc(srv_name));

            w.connect_spinner.set_visible(false);
            w.connect_spinner.set_spinning(false);

            w.connect_btn_label.set_label(tr.btn_disconnect());
            w.connect_btn
                .set_css_classes(&["pill", "destructive-action"]);
            w.connect_btn.set_sensitive(true);
        }
        VpnStatus::Disconnecting => {
            w.status_badge.set_label(tr.status_disconnecting());
            w.status_badge.set_css_classes(&["caption", "dim-label"]);

            w.connect_spinner.set_visible(true);
            w.connect_spinner.set_spinning(true);

            w.connect_btn_label.set_label(tr.status_disconnecting());
            w.connect_btn.set_sensitive(false);
        }
        VpnStatus::Error(err) => {
            tray.set_status(false);
            w.status_badge.set_label(tr.status_error());
            w.status_badge.set_css_classes(&["caption", "error"]);

            w.hero_icon
                .set_icon_name(Some("app.hirovpn.client-disconnected-symbolic"));
            w.hero_icon.set_css_classes(&["error"]);

            w.hero_status_title.set_label(tr.hero_failed());
            w.hero_status_desc.set_label(err);

            w.connect_spinner.set_visible(false);
            w.connect_spinner.set_spinning(false);

            w.connect_btn_label.set_label(tr.btn_retry());
            w.connect_btn
                .set_css_classes(&["pill", "suggested-action"]);
            w.connect_btn.set_sensitive(true);
        }
    }
}

fn transition_vpn_status(
    state: &Rc<RefCell<AppState>>,
    new_status: VpnStatus,
    w: &StatusWidgets,
) {
    let (prev_status, lang, srv_name) = {
        let mut st = state.borrow_mut();
        let prev = st.status.clone();
        st.status = new_status.clone();
        let srv = st.selected_node.as_ref().map(|n| n.name.clone());
        (prev, st.config.language, srv)
    };

    let tr = Tr::new(lang);
    {
        let st = state.borrow();
        render_status_ui(&new_status, srv_name.as_deref(), &tr, w, &st.tray);
    }

    if prev_status == new_status {
        return;
    }

    // Send desktop notifications strictly on real state transitions
    match &new_status {
        VpnStatus::Connected => {
            let notif = gio::Notification::new(tr.notif_connected_title());
            notif.set_body(Some(
                &tr.notif_connected_body(srv_name.as_deref().unwrap_or("Server")),
            ));
            let icon = gio::ThemedIcon::new("app.hirovpn.client-connected-symbolic");
            notif.set_icon(&icon);
            w.app
                .send_notification(Some("hirovpn-connection-status"), &notif);
        }
        VpnStatus::Disconnected => {
            if matches!(
                prev_status,
                VpnStatus::Connected | VpnStatus::Disconnecting
            ) {
                let notif = gio::Notification::new(tr.notif_disconnected_title());
                notif.set_body(Some(tr.notif_disconnected_body()));
                let icon = gio::ThemedIcon::new("app.hirovpn.client-disconnected-symbolic");
                notif.set_icon(&icon);
                w.app
                    .send_notification(Some("hirovpn-connection-status"), &notif);
            }
        }
        VpnStatus::Error(err) => {
            let notif = gio::Notification::new(tr.notif_error_title());
            notif.set_body(Some(err));
            let icon = gio::ThemedIcon::new("app.hirovpn.client-disconnected-symbolic");
            notif.set_icon(&icon);
            w.app
                .send_notification(Some("hirovpn-connection-status"), &notif);
        }
        VpnStatus::Connecting | VpnStatus::Disconnecting => {}
    }
}

#[allow(deprecated)]
pub fn build_ui(app: &adw::Application) {
    let (event_tx, event_rx) = async_channel::unbounded::<UiEvent>();
    let (log_tx, log_rx) = async_channel::unbounded::<String>();

    let initial_config = load_settings();
    let current_lang = initial_config.language;

    let tray = TrayManager::new(Some(event_tx.clone()));
    tray.set_status(false);

    let state = Rc::new(RefCell::new(AppState {
        config: initial_config,
        servers: Vec::new(),
        status: VpnStatus::Disconnected,
        active_run_id: None,
        xray: XrayManager::new(Some(event_tx.clone())),
        selected_node: None,
        sub_data: None,
        tray,
        is_fetching_sub: false,
        pending_pings: 0,
    }));

    let toast_overlay = adw::ToastOverlay::new();
    let tr = Tr::new(current_lang);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(tr.app_title())
        .default_width(900)
        .default_height(720)
        .content(&toast_overlay)
        .build();

    let root_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .build();
    toast_overlay.set_child(Some(&root_box));

    // Header Bar
    let header_bar = adw::HeaderBar::new();
    let view_title = adw::ViewSwitcherTitle::new();
    header_bar.set_title_widget(Some(&view_title));

    let status_badge = gtk4::Label::builder()
        .label(tr.status_disconnected())
        .css_classes(["caption", "dim-label"])
        .margin_start(12)
        .margin_end(12)
        .build();
    header_bar.pack_start(&status_badge);

    let lang_btn = gtk4::Button::builder()
        .label(tr.lang_switch_btn())
        .tooltip_text(tr.lang_switch_tooltip())
        .css_classes(["flat"])
        .valign(gtk4::Align::Center)
        .build();
    header_bar.pack_end(&lang_btn);

    root_box.append(&header_bar);

    let view_stack = adw::ViewStack::new();
    view_title.set_stack(Some(&view_stack));
    view_stack.set_vexpand(true);
    root_box.append(&view_stack);

    let switcher_bar = adw::ViewSwitcherBar::builder().stack(&view_stack).build();
    root_box.append(&switcher_bar);

    // ==========================================
    // 1. DASHBOARD PAGE (VPN TAB)
    // ==========================================
    let dashboard_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    let dashboard_clamp = adw::Clamp::builder()
        .maximum_size(700)
        .margin_top(20)
        .margin_bottom(24)
        .margin_start(16)
        .margin_end(16)
        .build();
    let dashboard_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .build();
    dashboard_clamp.set_child(Some(&dashboard_box));
    dashboard_scroll.set_child(Some(&dashboard_clamp));

    // Hero Connection Card
    let hero_frame = gtk4::Frame::builder().css_classes(["card"]).build();
    let hero_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(14)
        .margin_top(28)
        .margin_bottom(28)
        .margin_start(24)
        .margin_end(24)
        .halign(gtk4::Align::Center)
        .build();

    let hero_icon = gtk4::Image::builder()
        .icon_name("app.hirovpn.client-disconnected-symbolic")
        .pixel_size(72)
        .css_classes(["error"])
        .build();
    hero_box.append(&hero_icon);

    let hero_status_title = gtk4::Label::builder()
        .label(tr.hero_ready())
        .css_classes(["title-1"])
        .build();
    hero_box.append(&hero_status_title);

    let hero_status_desc = gtk4::Label::builder()
        .label(tr.hero_ready_desc())
        .css_classes(["body", "dim-label"])
        .wrap(true)
        .justify(gtk4::Justification::Center)
        .build();
    hero_box.append(&hero_status_desc);

    let connect_btn_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .halign(gtk4::Align::Center)
        .build();
    let connect_spinner = gtk4::Spinner::builder()
        .spinning(false)
        .visible(false)
        .build();
    let connect_btn_label = gtk4::Label::builder()
        .label(tr.btn_connect())
        .css_classes(["title-3"])
        .build();
    connect_btn_box.append(&connect_spinner);
    connect_btn_box.append(&connect_btn_label);

    let connect_btn = gtk4::Button::builder()
        .child(&connect_btn_box)
        .css_classes(["pill", "suggested-action"])
        .margin_top(6)
        .width_request(240)
        .height_request(52)
        .build();
    hero_box.append(&connect_btn);

    hero_frame.set_child(Some(&hero_box));
    dashboard_box.append(&hero_frame);

    let status_widgets = StatusWidgets {
        app: app.clone(),
        status_badge: status_badge.clone(),
        hero_icon: hero_icon.clone(),
        hero_status_title: hero_status_title.clone(),
        hero_status_desc: hero_status_desc.clone(),
        connect_spinner: connect_spinner.clone(),
        connect_btn_label: connect_btn_label.clone(),
        connect_btn: connect_btn.clone(),
    };

    // Active Server Card
    let active_server_group = adw::PreferencesGroup::builder()
        .title(tr.active_server())
        .build();
    let active_server_icon = gtk4::Image::from_icon_name("preferences-system-network-symbolic");
    let active_server_row = adw::ActionRow::builder()
        .title(tr.no_server_selected())
        .subtitle(tr.select_server_hint())
        .activatable(true)
        .build();
    active_server_row.add_prefix(&active_server_icon);

    let change_server_btn = gtk4::Button::builder()
        .label(tr.btn_select())
        .valign(gtk4::Align::Center)
        .css_classes(["flat"])
        .build();
    active_server_row.add_suffix(&change_server_btn);
    active_server_group.add(&active_server_row);
    dashboard_box.append(&active_server_group);

    // Connected Devices Section on Dashboard
    let dashboard_devices_group = adw::PreferencesGroup::builder()
        .title(tr.devices_section())
        .build();
    let dash_device_icon = gtk4::Image::from_icon_name("laptop-symbolic");
    let dash_device_row = adw::ActionRow::builder()
        .title(tr.devices_count_title(
            state.borrow().config.connected_devices,
            state.borrow().config.max_devices,
        ))
        .subtitle(tr.devices_count_desc(state.borrow().config.max_devices))
        .activatable(true)
        .build();
    dash_device_row.add_prefix(&dash_device_icon);

    let dash_device_badge = gtk4::Label::builder()
        .label("● Active")
        .css_classes(["caption", "success"])
        .valign(gtk4::Align::Center)
        .build();
    dash_device_row.add_suffix(&dash_device_badge);
    dashboard_devices_group.add(&dash_device_row);
    dashboard_box.append(&dashboard_devices_group);

    // Connection Settings
    let settings_group = adw::PreferencesGroup::builder()
        .title(tr.connection_settings())
        .build();

    let proxy_switch_row = adw::SwitchRow::builder()
        .title(tr.gnome_system_proxy())
        .subtitle(tr.gnome_proxy_subtitle())
        .active(state.borrow().config.enable_system_proxy)
        .build();
    settings_group.add(&proxy_switch_row);

    let ports_icon = gtk4::Image::from_icon_name("network-wired-symbolic");
    let ports_row = adw::ActionRow::builder()
        .title(tr.proxy_ports())
        .subtitle(format!(
            "HTTP: 127.0.0.1:{}  |  SOCKS5: 127.0.0.1:{}",
            state.borrow().config.http_port,
            state.borrow().config.socks_port
        ))
        .build();
    ports_row.add_prefix(&ports_icon);
    settings_group.add(&ports_row);

    dashboard_box.append(&settings_group);

    let page_dash = view_stack.add_titled(&dashboard_scroll, Some("dash"), tr.tab_vpn());
    page_dash.set_icon_name(Some("network-vpn-symbolic"));

    // ==========================================
    // 2. SERVERS LIST PAGE
    // ==========================================
    let servers_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    let servers_clamp = adw::Clamp::builder()
        .maximum_size(700)
        .margin_top(16)
        .margin_bottom(24)
        .margin_start(16)
        .margin_end(16)
        .build();
    let servers_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .build();
    servers_clamp.set_child(Some(&servers_box));
    servers_scroll.set_child(Some(&servers_clamp));

    let servers_top_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .build();
    let search_entry = gtk4::SearchEntry::builder()
        .placeholder_text(tr.search_placeholder())
        .hexpand(true)
        .build();
    let ping_all_btn = gtk4::Button::builder()
        .icon_name("network-transmit-receive-symbolic")
        .tooltip_text(tr.tooltip_ping_all())
        .build();
    let refresh_servers_btn = gtk4::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text(tr.tooltip_refresh_servers())
        .build();
    servers_top_box.append(&search_entry);
    servers_top_box.append(&ping_all_btn);
    servers_top_box.append(&refresh_servers_btn);
    servers_box.append(&servers_top_box);

    let servers_list_group = adw::PreferencesGroup::builder()
        .title(tr.available_servers())
        .description(tr.available_servers_desc())
        .build();
    servers_box.append(&servers_list_group);

    let page_servers = view_stack.add_titled(&servers_scroll, Some("servers"), tr.tab_servers());
    page_servers.set_icon_name(Some("view-list-symbolic"));

    // ==========================================
    // 3. ACCOUNT & DEVICES PAGE
    // ==========================================
    let account_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    let account_clamp = adw::Clamp::builder()
        .maximum_size(700)
        .margin_top(20)
        .margin_bottom(24)
        .margin_start(16)
        .margin_end(16)
        .build();
    let account_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(18)
        .build();
    account_clamp.set_child(Some(&account_box));
    account_scroll.set_child(Some(&account_clamp));

    let profile_frame = gtk4::Frame::builder()
        .css_classes(["card"])
        .visible(state.borrow().config.is_authenticated)
        .build();
    let profile_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .margin_top(20)
        .margin_bottom(20)
        .margin_start(20)
        .margin_end(20)
        .build();

    let profile_header_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(16)
        .build();
    let profile_icon = gtk4::Image::builder()
        .icon_name("avatar-default-symbolic")
        .pixel_size(54)
        .css_classes(["accent"])
        .build();
    let profile_info_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .build();
    let profile_email_lbl = gtk4::Label::builder()
        .label(
            state
                .borrow()
                .config
                .auth_email
                .as_deref()
                .unwrap_or("User"),
        )
        .css_classes(["title-2"])
        .halign(gtk4::Align::Start)
        .build();
    let profile_status_lbl = gtk4::Label::builder()
        .label(tr.account_active())
        .css_classes(["caption", "success"])
        .halign(gtk4::Align::Start)
        .build();
    profile_info_box.append(&profile_email_lbl);
    profile_info_box.append(&profile_status_lbl);

    let logout_btn = gtk4::Button::builder()
        .label(tr.btn_logout())
        .css_classes(["destructive-action", "flat"])
        .valign(gtk4::Align::Center)
        .build();
    profile_header_box.append(&profile_icon);
    profile_header_box.append(&profile_info_box);
    profile_header_box.append(&logout_btn);
    profile_box.append(&profile_header_box);
    profile_frame.set_child(Some(&profile_box));
    account_box.append(&profile_frame);

    // Subscription Plan Group
    let plan_group = adw::PreferencesGroup::builder()
        .title(tr.plans_section_title())
        .description(tr.plans_section_desc())
        .build();

    let plan_strings_en = [
        SubscriptionPlan::Legend.display_label(Language::En),
        SubscriptionPlan::Premium.display_label(Language::En),
        SubscriptionPlan::Base.display_label(Language::En),
    ];
    let plan_strings_ru = [
        SubscriptionPlan::Legend.display_label(Language::Ru),
        SubscriptionPlan::Premium.display_label(Language::Ru),
        SubscriptionPlan::Base.display_label(Language::Ru),
    ];

    let plan_model = gtk4::StringList::new(match state.borrow().config.language {
        Language::En => &plan_strings_en,
        Language::Ru => &plan_strings_ru,
    });

    let plan_combo = adw::ComboRow::builder()
        .title(tr.current_plan_row())
        .model(&plan_model)
        .selected(state.borrow().config.plan.to_index())
        .build();
    let plan_icon = gtk4::Image::from_icon_name("starred-symbolic");
    plan_combo.add_prefix(&plan_icon);

    let plan_features_row = adw::ActionRow::builder()
        .title(
            state
                .borrow()
                .config
                .plan
                .features(state.borrow().config.language),
        )
        .css_classes(["caption", "dim-label"])
        .build();

    plan_group.add(&plan_combo);
    plan_group.add(&plan_features_row);
    account_box.append(&plan_group);

    {
        let state_plan = state.clone();
        let event_tx_plan = event_tx.clone();
        let toast_plan = toast_overlay.clone();
        let plan_features_row_clone = plan_features_row.clone();
        plan_combo.connect_selected_notify(move |combo| {
            let sel = combo.selected();
            let new_plan = SubscriptionPlan::from_index(sel);
            if new_plan == state_plan.borrow().config.plan {
                return;
            }
            let new_max = new_plan.max_devices();
            {
                let mut st = state_plan.borrow_mut();
                st.config.plan = new_plan;
                st.config.max_devices = new_max;
                save_settings(&st.config);
            }
            let lang = state_plan.borrow().config.language;
            let tr_curr = Tr::new(lang);
            plan_features_row_clone.set_title(new_plan.features(lang));
            let plan_title = new_plan.name(lang);
            toast_plan.add_toast(adw::Toast::new(
                &tr_curr.plan_updated_toast(plan_title, new_max),
            ));
            let _ = event_tx_plan.send_blocking(UiEvent::DevicesUpdated);
            info!(
                target: "ui",
                "Subscription plan updated to {:?} (max devices: {})",
                new_plan, new_max
            );
        });
    }

    // Active Account Devices
    let account_devices_group = adw::PreferencesGroup::builder()
        .title(tr.devices_section())
        .description(tr.devices_count_desc(state.borrow().config.max_devices))
        .build();

    let total_devices_row = adw::ActionRow::builder()
        .title(tr.devices_count_title(
            state.borrow().config.connected_devices,
            state.borrow().config.max_devices,
        ))
        .subtitle(tr.plan_limit_subtitle(
            state
                .borrow()
                .config
                .plan
                .name(state.borrow().config.language),
            state.borrow().config.max_devices,
        ))
        .build();
    let total_dev_icon = gtk4::Image::from_icon_name("network-workgroup-symbolic");
    total_devices_row.add_prefix(&total_dev_icon);

    let add_device_btn = gtk4::Button::builder()
        .label(tr.btn_add_device())
        .css_classes(["suggested-action"])
        .valign(gtk4::Align::Center)
        .build();
    total_devices_row.add_suffix(&add_device_btn);
    account_devices_group.add(&total_devices_row);

    let added_device_widgets = Rc::new(RefCell::new(Vec::<gtk4::Widget>::new()));
    let rebuild_device_rows = Rc::new({
        let account_devices_group = account_devices_group.clone();
        let added_device_widgets = added_device_widgets.clone();
        let state = state.clone();
        let event_tx = event_tx.clone();
        let toast_overlay = toast_overlay.clone();

        move || {
            let tr_curr = Tr::new(state.borrow().config.language);
            for w in added_device_widgets.borrow_mut().drain(..) {
                account_devices_group.remove(&w);
            }

            let devices = state.borrow().config.devices.clone();
            for dev in devices {
                let icon_name = match dev.platform.as_str() {
                    "Android" | "iOS" => "phone-symbolic",
                    "Mac OS" => "laptop-symbolic",
                    "Android TV" | "Apple TV" => "tv-symbolic",
                    _ => "computer-symbolic",
                };

                let sub_text = format!(
                    "{} • {}",
                    dev.platform,
                    if dev.is_current {
                        tr_curr.device_active_status()
                    } else {
                        "Connected Session"
                    }
                );

                let display_title = if dev.is_current {
                    tr_curr.device_this_pc().to_string()
                } else {
                    dev.name.clone()
                };

                let row = adw::ActionRow::builder()
                    .title(&display_title)
                    .subtitle(&sub_text)
                    .build();

                let img = gtk4::Image::from_icon_name(icon_name);
                row.add_prefix(&img);

                if dev.is_current {
                    let badge = gtk4::Label::builder()
                        .label("● Active")
                        .css_classes(["caption", "success"])
                        .valign(gtk4::Align::Center)
                        .build();
                    row.add_suffix(&badge);
                } else {
                    let del_btn = gtk4::Button::builder()
                        .icon_name("user-trash-symbolic")
                        .css_classes(["flat", "destructive-action"])
                        .valign(gtk4::Align::Center)
                        .tooltip_text("Disconnect device")
                        .build();

                    let state_del = state.clone();
                    let event_tx_del = event_tx.clone();
                    let toast_del = toast_overlay.clone();
                    let dev_id = dev.id.clone();
                    let dev_name = dev.name.clone();

                    del_btn.connect_clicked(move |_| {
                        {
                            let mut st = state_del.borrow_mut();
                            st.config.devices.retain(|d| d.id != dev_id);
                            st.config.connected_devices = st.config.devices.len() as u32;
                            save_settings(&st.config);
                        }
                        let tr_del = Tr::new(state_del.borrow().config.language);
                        toast_del.add_toast(adw::Toast::new(&tr_del.device_removed_toast(&dev_name)));
                        info!(target: "ui", "Removed authorized device: {}", dev_name);
                        let _ = event_tx_del.send_blocking(UiEvent::DevicesUpdated);
                    });

                    row.add_suffix(&del_btn);
                }

                account_devices_group.add(&row);
                added_device_widgets.borrow_mut().push(row.upcast());
            }
        }
    });

    rebuild_device_rows();
    account_box.append(&account_devices_group);

    // Supported Platforms
    let platforms_group = adw::PreferencesGroup::builder()
        .title(tr.platforms_title())
        .description(tr.platforms_desc())
        .build();

    let p_linux = adw::ActionRow::builder()
        .title("Linux")
        .subtitle(tr.platform_linux_sub())
        .build();
    p_linux.add_prefix(&gtk4::Image::from_icon_name("computer-symbolic"));
    platforms_group.add(&p_linux);

    let p_android = adw::ActionRow::builder()
        .title("Android")
        .subtitle(tr.platform_android_sub())
        .build();
    p_android.add_prefix(&gtk4::Image::from_icon_name("phone-symbolic"));
    platforms_group.add(&p_android);

    let p_ios = adw::ActionRow::builder()
        .title("iOS")
        .subtitle(tr.platform_ios_sub())
        .build();
    p_ios.add_prefix(&gtk4::Image::from_icon_name("phone-symbolic"));
    platforms_group.add(&p_ios);

    let p_win = adw::ActionRow::builder()
        .title("Windows")
        .subtitle(tr.platform_windows_sub())
        .build();
    p_win.add_prefix(&gtk4::Image::from_icon_name("computer-symbolic"));
    platforms_group.add(&p_win);

    let p_mac = adw::ActionRow::builder()
        .title("Mac OS")
        .subtitle(tr.platform_mac_sub())
        .build();
    p_mac.add_prefix(&gtk4::Image::from_icon_name("laptop-symbolic"));
    platforms_group.add(&p_mac);

    let p_tv = adw::ActionRow::builder()
        .title("Android TV")
        .subtitle(tr.platform_android_tv_sub())
        .build();
    p_tv.add_prefix(&gtk4::Image::from_icon_name("tv-symbolic"));
    platforms_group.add(&p_tv);

    let p_appletv = adw::ActionRow::builder()
        .title("Apple TV")
        .subtitle(tr.platform_apple_tv_sub())
        .build();
    p_appletv.add_prefix(&gtk4::Image::from_icon_name("tv-symbolic"));
    platforms_group.add(&p_appletv);

    account_box.append(&platforms_group);

    add_device_btn.connect_clicked({
        let state = state.clone();
        let window = window.clone();
        let toast_overlay = toast_overlay.clone();
        let event_tx = event_tx.clone();

        move |_| {
            let tr_curr = Tr::new(state.borrow().config.language);
            let count = state.borrow().config.devices.len() as u32;
            let max = state.borrow().config.max_devices;

            if count >= max {
                toast_overlay.add_toast(adw::Toast::new(&tr_curr.device_limit_reached(count, max)));
                return;
            }

            let dialog = adw::MessageDialog::builder()
                .transient_for(&window)
                .heading(tr_curr.add_device_title())
                .body(tr_curr.add_device_desc())
                .build();

            let content_box = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(12)
                .margin_top(12)
                .margin_bottom(12)
                .build();

            let name_entry = adw::EntryRow::builder()
                .title(tr_curr.device_name_label())
                .tooltip_text(tr_curr.device_name_placeholder())
                .build();

            let platform_strings = [
                "Android",
                "iOS",
                "Windows",
                "Mac OS",
                "Linux",
                "Android TV",
                "Apple TV",
            ];
            let platform_model = gtk4::StringList::new(&platform_strings);
            let platform_row = adw::ComboRow::builder()
                .title(tr_curr.platform_label())
                .model(&platform_model)
                .build();

            let pref_grp = adw::PreferencesGroup::new();
            pref_grp.add(&name_entry);
            pref_grp.add(&platform_row);
            content_box.append(&pref_grp);

            dialog.set_extra_child(Some(&content_box));
            dialog.add_response("cancel", tr_curr.btn_cancel());
            dialog.add_response("add", tr_curr.btn_add());
            dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);

            let state_inner = state.clone();
            let event_tx_inner = event_tx.clone();
            let toast_inner = toast_overlay.clone();

            dialog.connect_response(None, move |_, response| {
                if response == "add" {
                    let sel_idx = platform_row.selected() as usize;
                    let platform = platform_strings
                        .get(sel_idx)
                        .unwrap_or(&"Android")
                        .to_string();
                    let raw_name = name_entry.text().to_string();
                    let name = if raw_name.trim().is_empty() {
                        format!("{} Device", platform)
                    } else {
                        raw_name.trim().to_string()
                    };

                    let new_dev = DeviceItem {
                        id: format!(
                            "dev_{}_{}",
                            platform.to_lowercase().replace(' ', "_"),
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0)
                        ),
                        name: name.clone(),
                        platform,
                        is_current: false,
                        added_at: "Today".to_string(),
                    };

                    {
                        let mut st = state_inner.borrow_mut();
                        st.config.devices.push(new_dev);
                        st.config.connected_devices = st.config.devices.len() as u32;
                        save_settings(&st.config);
                    }

                    let tr_inner_res = Tr::new(state_inner.borrow().config.language);
                    toast_inner.add_toast(adw::Toast::new(&tr_inner_res.device_added_toast(&name)));
                    let _ = event_tx_inner.send_blocking(UiEvent::DevicesUpdated);
                    info!(target: "ui", "Added authorized device: {}", name);
                }
            });

            dialog.present();
        }
    });

    // Browser Sign-In Group
    let login_group = adw::PreferencesGroup::builder()
        .title(tr.account_title())
        .description(tr.login_desc())
        .visible(!state.borrow().config.is_authenticated)
        .build();

    let browser_login_icon = gtk4::Image::from_icon_name("web-browser-symbolic");
    let browser_login_row = adw::ActionRow::builder()
        .title(tr.browser_login_row())
        .subtitle(tr.browser_login_subtitle())
        .activatable(true)
        .build();
    browser_login_row.add_prefix(&browser_login_icon);
    let open_login_btn = gtk4::Button::builder()
        .label(tr.btn_open_browser())
        .icon_name("external-link-symbolic")
        .css_classes(["suggested-action"])
        .valign(gtk4::Align::Center)
        .build();
    browser_login_row.add_suffix(&open_login_btn);
    login_group.add(&browser_login_row);

    let browser_account_icon = gtk4::Image::from_icon_name("avatar-default-symbolic");
    let browser_account_row = adw::ActionRow::builder()
        .title(tr.browser_account_row())
        .subtitle(tr.browser_account_subtitle())
        .activatable(true)
        .build();
    browser_account_row.add_prefix(&browser_account_icon);
    let open_account_btn = gtk4::Button::builder()
        .label(tr.btn_open_browser())
        .icon_name("external-link-symbolic")
        .valign(gtk4::Align::Center)
        .build();
    browser_account_row.add_suffix(&open_account_btn);
    login_group.add(&browser_account_row);

    account_box.append(&login_group);

    // Direct Subscription Link Settings
    let sub_pref_group = adw::PreferencesGroup::builder()
        .title(tr.sub_section_title())
        .description(tr.sub_section_desc())
        .build();

    let sub_entry_row = adw::EntryRow::builder()
        .title(tr.sub_url_title())
        .text(&state.borrow().config.subscription_url)
        .show_apply_button(true)
        .build();
    let paste_sub_btn = gtk4::Button::builder()
        .icon_name("edit-paste-symbolic")
        .tooltip_text(tr.tooltip_paste_sub())
        .css_classes(["flat"])
        .valign(gtk4::Align::Center)
        .build();
    sub_entry_row.add_suffix(&paste_sub_btn);
    sub_pref_group.add(&sub_entry_row);

    let fetch_sub_icon = gtk4::Image::from_icon_name("folder-download-symbolic");
    let fetch_sub_row = adw::ActionRow::builder()
        .title(tr.load_servers_row())
        .subtitle(tr.load_servers_desc())
        .activatable(true)
        .build();
    fetch_sub_row.add_prefix(&fetch_sub_icon);

    let fetch_sub_btn = gtk4::Button::builder()
        .label(tr.btn_update())
        .css_classes(["suggested-action"])
        .valign(gtk4::Align::Center)
        .build();
    fetch_sub_row.add_suffix(&fetch_sub_btn);
    sub_pref_group.add(&fetch_sub_row);

    let sub_status_icon = gtk4::Image::from_icon_name("dialog-information-symbolic");
    let sub_status_row = adw::ActionRow::builder()
        .title(tr.subscription_status_title())
        .subtitle(tr.total_servers(0))
        .build();
    sub_status_row.add_prefix(&sub_status_icon);
    sub_pref_group.add(&sub_status_row);

    account_box.append(&sub_pref_group);

    let page_acc = view_stack.add_titled(&account_scroll, Some("account"), tr.tab_account());
    page_acc.set_icon_name(Some("avatar-default-symbolic"));

    // ==========================================
    // 4. LOGS TAB
    // ==========================================
    let logs_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(16)
        .margin_end(16)
        .build();

    let logs_top_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .build();
    let logs_title = gtk4::Label::builder()
        .label(tr.logs_title())
        .css_classes(["heading"])
        .hexpand(true)
        .halign(gtk4::Align::Start)
        .build();
    let copy_logs_btn = gtk4::Button::builder()
        .label(tr.btn_copy())
        .icon_name("edit-copy-symbolic")
        .build();
    let clear_logs_btn = gtk4::Button::builder()
        .label(tr.btn_clear())
        .icon_name("user-trash-symbolic")
        .build();
    logs_top_box.append(&logs_title);
    logs_top_box.append(&copy_logs_btn);
    logs_top_box.append(&clear_logs_btn);
    logs_box.append(&logs_top_box);

    let logs_scroll = gtk4::ScrolledWindow::builder().vexpand(true).build();
    let logs_text_view = gtk4::TextView::builder()
        .editable(false)
        .monospace(true)
        .cursor_visible(false)
        .wrap_mode(gtk4::WrapMode::WordChar)
        .left_margin(8)
        .right_margin(8)
        .top_margin(8)
        .bottom_margin(8)
        .build();
    let logs_buffer = logs_text_view.buffer();
    let logs_end_mark = logs_buffer.create_mark(Some("log_end"), &logs_buffer.end_iter(), false);
    logs_scroll.set_child(Some(&logs_text_view));
    logs_box.append(&logs_scroll);

    let page_logs = view_stack.add_titled(&logs_box, Some("logs"), tr.tab_logs());
    page_logs.set_icon_name(Some("utilities-terminal-symbolic"));

    // Attach unified logger to GTK Logs tab and stream incoming lines with auto-scroll & capping
    crate::logger::attach_ui_sender(log_tx);
    {
        let logs_buffer = logs_buffer.clone();
        let logs_text_view = logs_text_view.clone();
        let logs_scroll = logs_scroll.clone();
        glib::spawn_future_local(async move {
            while let Ok(line) = log_rx.recv().await {
                let vadj = logs_scroll.vadjustment();
                let at_bottom = vadj.value() + vadj.page_size() >= vadj.upper() - 48.0
                    || vadj.upper() <= vadj.page_size();

                let mut end = logs_buffer.end_iter();
                logs_buffer.insert(&mut end, &line);
                logs_buffer.insert(&mut end, "\n");

                let total_lines = logs_buffer.line_count();
                if total_lines > MAX_UI_LOG_LINES {
                    let excess = total_lines - MAX_UI_LOG_LINES;
                    let mut start = logs_buffer.start_iter();
                    if let Some(mut cut) = logs_buffer.iter_at_line(excess) {
                        logs_buffer.delete(&mut start, &mut cut);
                    }
                }

                if at_bottom {
                    let end_iter = logs_buffer.end_iter();
                    logs_buffer.move_mark(&logs_end_mark, &end_iter);
                    logs_text_view.scroll_mark_onscreen(&logs_end_mark);
                }
            }
        });
    }

    // ==========================================
    // SHARED ACTIONS (VPN CONNECT / DISCONNECT)
    // ==========================================
    let start_disconnect_action: Rc<dyn Fn(bool)> = Rc::new({
        let state = state.clone();
        let event_tx = event_tx.clone();
        let status_widgets = status_widgets.clone();

        move |node_switched: bool| {
            let current = state.borrow().status.clone();
            if !matches!(current, VpnStatus::Connected | VpnStatus::Connecting) {
                return;
            }
            info!(target: "ui", "Disconnecting VPN (node_switched={})", node_switched);
            transition_vpn_status(&state, VpnStatus::Disconnecting, &status_widgets);

            let xray = state.borrow().xray.clone();
            let disable_proxy = state.borrow().config.enable_system_proxy;
            let event_tx = event_tx.clone();

            crate::tokio_rt().spawn_blocking(move || {
                xray.stop();
                if disable_proxy {
                    let _ = disable_system_proxy();
                }
                let _ = event_tx.send_blocking(UiEvent::DisconnectFinished { node_switched });
            });
        }
    });

    let toggle_vpn_action: Rc<dyn Fn()> = Rc::new({
        let state = state.clone();
        let event_tx = event_tx.clone();
        let toast_overlay = toast_overlay.clone();
        let status_widgets = status_widgets.clone();
        let start_disconnect = start_disconnect_action.clone();

        move || {
            let current_status = state.borrow().status.clone();
            let tr_curr = Tr::new(state.borrow().config.language);

            match current_status {
                VpnStatus::Connected => {
                    start_disconnect(false);
                }
                VpnStatus::Disconnected | VpnStatus::Error(_) => {
                    let node = state.borrow().selected_node.clone();
                    let Some(node) = node else {
                        toast_overlay
                            .add_toast(adw::Toast::new(tr_curr.toast_select_server_first()));
                        return;
                    };

                    transition_vpn_status(&state, VpnStatus::Connecting, &status_widgets);

                    let (http_port, socks_port, enable_sys_proxy, xray) = {
                        let st = state.borrow();
                        (
                            st.config.http_port,
                            st.config.socks_port,
                            st.config.enable_system_proxy,
                            st.xray.clone(),
                        )
                    };
                    let node_name = node.name.clone();
                    let event_tx = event_tx.clone();

                    crate::tokio_rt().spawn_blocking(move || {
                        match xray.start(&node, http_port, socks_port) {
                            Ok(run_id) => {
                                if enable_sys_proxy {
                                    if let Err(e) = set_system_proxy(http_port, socks_port) {
                                        warn!(target: "ui", "System proxy setup failed: {}", e);
                                    }
                                }
                                let _ = event_tx.send_blocking(UiEvent::ConnectFinished {
                                    run_id,
                                    node_name,
                                    result: Ok(()),
                                });
                            }
                            Err(e) => {
                                let _ = event_tx.send_blocking(UiEvent::ConnectFinished {
                                    run_id: 0,
                                    node_name,
                                    result: Err(e),
                                });
                            }
                        }
                    });
                }
                VpnStatus::Connecting | VpnStatus::Disconnecting => {
                    debug!(target: "ui", "Ignoring VPN toggle while transition is in progress");
                }
            }
        }
    });

    // ==========================================
    // REBUILD SERVER LIST LOGIC
    // ==========================================
    let server_rows_map = Rc::new(RefCell::new(HashMap::<String, adw::ActionRow>::new()));
    let added_server_rows = Rc::new(RefCell::new(Vec::<gtk4::Widget>::new()));

    type RebuildCallback = Rc<RefCell<Option<Rc<dyn Fn(&str)>>>>;
    let rebuild_server_list: RebuildCallback = Rc::new(RefCell::new(None));
    let rebuild_fn: Rc<dyn Fn(&str)> = Rc::new({
        let state = state.clone();
        let servers_list_group = servers_list_group.clone();
        let server_rows_map = server_rows_map.clone();
        let added_server_rows = added_server_rows.clone();
        let active_server_row = active_server_row.clone();
        let sub_status_row = sub_status_row.clone();
        let view_stack = view_stack.clone();
        let start_disconnect = start_disconnect_action.clone();
        let search_entry = search_entry.clone();
        let rebuild_holder = rebuild_server_list.clone();

        move |filter: &str| {
            let st = state.borrow();
            let tr_curr = Tr::new(st.config.language);
            let mut map = server_rows_map.borrow_mut();
            map.clear();

            for row in added_server_rows.borrow_mut().drain(..) {
                servers_list_group.remove(&row);
            }

            let filter_lc = filter.to_lowercase();
            let mut visible_count = 0;

            for node in &st.servers {
                let matches_filter = filter_lc.is_empty()
                    || node.name.to_lowercase().contains(&filter_lc)
                    || node.location.to_lowercase().contains(&filter_lc);

                if !matches_filter {
                    continue;
                }
                visible_count += 1;

                let is_selected = st
                    .selected_node
                    .as_ref()
                    .map(|n| n.id == node.id)
                    .unwrap_or(false);

                let ping_str = match node.ping_ms {
                    Some(ms) => format!("⚡ {} ms", ms),
                    None => "⏱ —".to_string(),
                };

                let row = adw::ActionRow::builder()
                    .title(&node.name)
                    .subtitle(tr_curr.server_location_sub(&node.location, &ping_str))
                    .activatable(true)
                    .build();

                if is_selected {
                    let check_icon = gtk4::Image::builder()
                        .icon_name("object-select-symbolic")
                        .css_classes(["accent"])
                        .build();
                    row.add_suffix(&check_icon);
                }

                let node_clone = node.clone();
                let state_inner = state.clone();
                let active_server_row_inner = active_server_row.clone();
                let view_stack_inner = view_stack.clone();
                let start_disconnect_inner = start_disconnect.clone();
                let search_entry_inner = search_entry.clone();
                let rebuild_holder_inner = rebuild_holder.clone();

                row.connect_activated(move |_| {
                    let (changed, needs_disconnect) = {
                        let mut st = state_inner.borrow_mut();
                        let prev_id = st.selected_node.as_ref().map(|n| n.id.clone());
                        let changed = prev_id.as_deref() != Some(node_clone.id.as_str());
                        st.selected_node = Some(node_clone.clone());
                        st.config.selected_node_id = Some(node_clone.id.clone());
                        save_settings(&st.config);
                        let active_tunnel =
                            matches!(st.status, VpnStatus::Connected | VpnStatus::Connecting);
                        (changed, changed && active_tunnel)
                    };

                    let tr_inner = Tr::new(state_inner.borrow().config.language);
                    active_server_row_inner.set_title(&node_clone.name);
                    active_server_row_inner.set_subtitle(&tr_inner.server_active_sub(
                        &node_clone.location,
                        node_clone.server_port.unwrap_or(443),
                    ));
                    view_stack_inner.set_visible_child_name("dash");

                    if changed {
                        info!(
                            target: "ui",
                            "Selected server: {} ({})",
                            node_clone.name, node_clone.location
                        );
                        if let Some(ref rebuild) = *rebuild_holder_inner.borrow() {
                            rebuild(search_entry_inner.text().as_str());
                        }
                    }

                    if needs_disconnect {
                        start_disconnect_inner(true);
                    }
                });

                servers_list_group.add(&row);
                added_server_rows
                    .borrow_mut()
                    .push(row.clone().upcast());
                map.insert(node.id.clone(), row);
            }

            if let Some(ref sub) = st.sub_data {
                sub_status_row.set_subtitle(&tr_curr.subscription_info_formatted(
                    st.servers.len(),
                    sub.download_bytes,
                    sub.expire_timestamp,
                ));
            } else {
                sub_status_row.set_subtitle(&tr_curr.total_servers(st.servers.len()));
            }

            if visible_count == 0 && !st.servers.is_empty() {
                let empty_row = adw::ActionRow::builder()
                    .title(tr_curr.no_servers_found())
                    .subtitle(tr_curr.try_different_query())
                    .build();
                servers_list_group.add(&empty_row);
                added_server_rows.borrow_mut().push(empty_row.upcast());
            }
        }
    });
    *rebuild_server_list.borrow_mut() = Some(rebuild_fn.clone());

    change_server_btn.connect_clicked({
        let view_stack = view_stack.clone();
        move |_| {
            view_stack.set_visible_child_name("servers");
        }
    });

    active_server_row.connect_activated({
        let view_stack = view_stack.clone();
        move |_| {
            view_stack.set_visible_child_name("servers");
        }
    });

    dash_device_row.connect_activated({
        let view_stack = view_stack.clone();
        move |_| {
            view_stack.set_visible_child_name("account");
        }
    });

    search_entry.connect_search_changed({
        let rebuild = rebuild_fn.clone();
        move |entry| {
            rebuild(entry.text().as_str());
        }
    });

    proxy_switch_row.connect_active_notify({
        let state = state.clone();
        move |switch| {
            let active = switch.is_active();
            let (is_connected, http_port, socks_port) = {
                let mut st = state.borrow_mut();
                st.config.enable_system_proxy = active;
                save_settings(&st.config);
                (
                    st.status == VpnStatus::Connected,
                    st.config.http_port,
                    st.config.socks_port,
                )
            };
            info!(target: "ui", "System proxy preference changed: enabled={}", active);
            if is_connected {
                crate::tokio_rt().spawn_blocking(move || {
                    if active {
                        let _ = set_system_proxy(http_port, socks_port);
                    } else {
                        let _ = disable_system_proxy();
                    }
                });
            }
        }
    });

    // Language switch button
    lang_btn.connect_clicked({
        let state = state.clone();
        let event_tx = event_tx.clone();
        move |_| {
            let new_lang = {
                let mut st = state.borrow_mut();
                let toggled = match st.config.language {
                    Language::En => Language::Ru,
                    Language::Ru => Language::En,
                };
                st.config.language = toggled;
                save_settings(&st.config);
                toggled
            };
            let _ = event_tx.send_blocking(UiEvent::LanguageChanged(new_lang));
        }
    });

    // Fetch subscription logic
    let fetch_sub_action = Rc::new({
        let state = state.clone();
        let event_tx = event_tx.clone();
        let toast_overlay = toast_overlay.clone();
        move || {
            let (url, already_fetching, lang) = {
                let mut st = state.borrow_mut();
                if st.is_fetching_sub {
                    return;
                }
                let url = st.config.subscription_url.clone();
                if url.trim().is_empty() {
                    return;
                }
                st.is_fetching_sub = true;
                (url, false, st.config.language)
            };
            if already_fetching {
                return;
            }

            let tr_curr = Tr::new(lang);
            let event_tx = event_tx.clone();
            toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_refreshing_servers()));

            crate::tokio_rt().spawn(async move {
                let res = fetch_subscription(&url).await;
                let _ = event_tx.send(UiEvent::SubscriptionFetched(res)).await;
            });
        }
    });

    fetch_sub_btn.connect_clicked({
        let fetch_sub = fetch_sub_action.clone();
        move |_| fetch_sub()
    });
    refresh_servers_btn.connect_clicked({
        let fetch_sub = fetch_sub_action.clone();
        move |_| fetch_sub()
    });
    fetch_sub_row.connect_activated({
        let fetch_sub = fetch_sub_action.clone();
        move |_| fetch_sub()
    });

    sub_entry_row.connect_apply({
        let state = state.clone();
        let fetch_sub = fetch_sub_action.clone();
        move |entry| {
            let text = entry.text().to_string();
            {
                let mut st = state.borrow_mut();
                st.config.subscription_url = text;
                save_settings(&st.config);
            }
            info!(target: "ui", "Updated subscription URL; refreshing server list");
            fetch_sub();
        }
    });

    // Browser Sign-In Actions
    let open_url_action = Rc::new({
        let toast_overlay = toast_overlay.clone();
        let state = state.clone();
        move |url: &'static str| {
            let tr_curr = Tr::new(state.borrow().config.language);
            match open_in_browser(url) {
                Ok(()) => toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_browser_opened())),
                Err(e) => toast_overlay.add_toast(adw::Toast::new(&e)),
            }
        }
    });

    open_login_btn.connect_clicked({
        let open_url = open_url_action.clone();
        move |_| open_url(HIROVPN_LOGIN_URL)
    });
    browser_login_row.connect_activated({
        let open_url = open_url_action.clone();
        move |_| open_url(HIROVPN_LOGIN_URL)
    });
    open_account_btn.connect_clicked({
        let open_url = open_url_action.clone();
        move |_| open_url(HIROVPN_ACCOUNT_URL)
    });
    browser_account_row.connect_activated({
        let open_url = open_url_action.clone();
        move |_| open_url(HIROVPN_ACCOUNT_URL)
    });

    paste_sub_btn.connect_clicked({
        let state = state.clone();
        let sub_entry_row = sub_entry_row.clone();
        let toast_overlay = toast_overlay.clone();
        let fetch_sub = fetch_sub_action.clone();
        move |_| {
            if let Some(display) = gdk4::Display::default() {
                let state = state.clone();
                let sub_entry_row = sub_entry_row.clone();
                let toast_overlay = toast_overlay.clone();
                let fetch_sub = fetch_sub.clone();
                display.clipboard().read_text_async(gio::Cancellable::NONE, move |res| {
                    let tr_curr = Tr::new(state.borrow().config.language);
                    if let Ok(Some(text)) = res {
                        if let Some(sub_url) = extract_subscription_from_text(&text) {
                            sub_entry_row.set_text(&sub_url);
                            {
                                let mut st = state.borrow_mut();
                                st.config.subscription_url = sub_url;
                                save_settings(&st.config);
                            }
                            fetch_sub();
                            return;
                        }
                    }
                    toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_clipboard_no_link()));
                });
            }
        }
    });

    // Logout Action
    logout_btn.connect_clicked({
        let state = state.clone();
        let event_tx = event_tx.clone();
        let toast_overlay = toast_overlay.clone();
        move |_| {
            let tr_curr = Tr::new(state.borrow().config.language);
            {
                let mut st = state.borrow_mut();
                st.config.is_authenticated = false;
                st.config.auth_email = None;
                st.config.auth_cookies = None;
                save_settings(&st.config);
            }
            let _ = event_tx.send_blocking(UiEvent::LoggedOut);
            toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_logged_out()));
        }
    });

    // Ping all servers
    ping_all_btn.connect_clicked({
        let state = state.clone();
        let event_tx = event_tx.clone();
        let toast_overlay = toast_overlay.clone();
        move |_| {
            let (tr_curr, servers) = {
                let mut st = state.borrow_mut();
                let tr_curr = Tr::new(st.config.language);
                if st.pending_pings > 0 {
                    return;
                }
                if st.servers.is_empty() {
                    toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_empty_servers()));
                    return;
                }
                let pingable: Vec<ServerNode> = st
                    .servers
                    .iter()
                    .filter(|n| n.server_address.is_some() && n.server_port.is_some())
                    .cloned()
                    .collect();
                st.pending_pings = pingable.len();
                (tr_curr, pingable)
            };

            if servers.is_empty() {
                toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_empty_servers()));
                return;
            }

            info!(target: "ping", "Starting TCP latency check for {} servers...", servers.len());
            toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_pinging()));

            for node in servers {
                if let (Some(addr), Some(port)) = (node.server_address, node.server_port) {
                    let event_tx = event_tx.clone();
                    let node_id = node.id.clone();
                    crate::tokio_rt().spawn(async move {
                        let ping = ping_server(&addr, port).await;
                        let _ = event_tx
                            .send(UiEvent::PingUpdated {
                                node_id,
                                ping_ms: ping,
                            })
                            .await;
                    });
                }
            }
        }
    });

    copy_logs_btn.connect_clicked({
        let logs_buffer = logs_buffer.clone();
        let toast_overlay = toast_overlay.clone();
        let state = state.clone();
        move |_| {
            let tr_curr = Tr::new(state.borrow().config.language);
            let start = logs_buffer.start_iter();
            let end = logs_buffer.end_iter();
            let text = logs_buffer.text(&start, &end, false);
            if let Some(display) = gdk4::Display::default() {
                display.clipboard().set_text(&text);
                toast_overlay.add_toast(adw::Toast::new(tr_curr.toast_logs_copied()));
            }
        }
    });

    clear_logs_btn.connect_clicked({
        let logs_buffer = logs_buffer.clone();
        move |_| {
            logs_buffer.set_text("");
            info!(target: "ui", "Logs buffer cleared");
        }
    });

    connect_btn.connect_clicked({
        let toggle = toggle_vpn_action.clone();
        move |_| toggle()
    });

    // ==========================================
    // PROCESS UI EVENTS (GTK Main Context)
    // ==========================================
    {
        let state = state.clone();
        let window = window.clone();
        let active_server_row = active_server_row.clone();
        let status_widgets = status_widgets.clone();
        let rebuild_fn = rebuild_fn.clone();
        let search_entry = search_entry.clone();
        let toast_overlay = toast_overlay.clone();
        let lang_btn = lang_btn.clone();

        let profile_frame = profile_frame.clone();
        let profile_status_lbl = profile_status_lbl.clone();
        let logout_btn = logout_btn.clone();
        let login_group = login_group.clone();
        let browser_login_row = browser_login_row.clone();
        let open_login_btn = open_login_btn.clone();
        let browser_account_row = browser_account_row.clone();
        let open_account_btn = open_account_btn.clone();
        let paste_sub_btn = paste_sub_btn.clone();
        let sub_entry_row = sub_entry_row.clone();
        let sub_pref_group = sub_pref_group.clone();
        let fetch_sub_row = fetch_sub_row.clone();
        let fetch_sub_btn = fetch_sub_btn.clone();
        let sub_status_row = sub_status_row.clone();

        let page_dash = page_dash.clone();
        let page_servers = page_servers.clone();
        let page_acc = page_acc.clone();
        let page_logs = page_logs.clone();
        let active_server_group = active_server_group.clone();
        let change_server_btn = change_server_btn.clone();
        let settings_group = settings_group.clone();
        let proxy_switch_row = proxy_switch_row.clone();
        let ports_row = ports_row.clone();
        let servers_list_group = servers_list_group.clone();
        let ping_all_btn = ping_all_btn.clone();
        let refresh_servers_btn = refresh_servers_btn.clone();
        let logs_title = logs_title.clone();
        let copy_logs_btn = copy_logs_btn.clone();
        let clear_logs_btn = clear_logs_btn.clone();

        let dashboard_devices_group = dashboard_devices_group.clone();
        let dash_device_row = dash_device_row.clone();
        let account_devices_group = account_devices_group.clone();
        let total_devices_row = total_devices_row.clone();
        let add_device_btn = add_device_btn.clone();
        let rebuild_device_rows = rebuild_device_rows.clone();
        let platforms_group = platforms_group.clone();
        let p_linux = p_linux.clone();
        let p_android = p_android.clone();
        let p_ios = p_ios.clone();
        let p_win = p_win.clone();
        let p_mac = p_mac.clone();
        let p_tv = p_tv.clone();
        let p_appletv = p_appletv.clone();
        let plan_group = plan_group.clone();
        let plan_combo = plan_combo.clone();
        let plan_features_row = plan_features_row.clone();
        let toggle_vpn_action = toggle_vpn_action.clone();

        glib::spawn_future_local(async move {
            while let Ok(event) = event_rx.recv().await {
                let tr = Tr::new(state.borrow().config.language);
                match event {
                    UiEvent::SubscriptionFetched(res) => {
                        state.borrow_mut().is_fetching_sub = false;
                        match res {
                            Ok(sub_data) => {
                                let count = sub_data.nodes.len();
                                let dl_bytes = sub_data.download_bytes;
                                let exp_ts = sub_data.expire_timestamp;

                                {
                                    let mut st = state.borrow_mut();
                                    st.servers = sub_data.nodes.clone();
                                    st.sub_data = Some(sub_data);

                                    let found = if let Some(ref sel_id) = st.config.selected_node_id
                                    {
                                        st.servers.iter().find(|n| &n.id == sel_id).cloned()
                                    } else {
                                        None
                                    };

                                    st.selected_node = found.or_else(|| st.servers.first().cloned());
                                    if let Some(ref sel) = st.selected_node {
                                        st.config.selected_node_id = Some(sel.id.clone());
                                    }
                                    st.config.download_bytes = dl_bytes;
                                    st.config.expire_timestamp = exp_ts;
                                    save_settings(&st.config);
                                }

                                if let Some(ref sel) = state.borrow().selected_node {
                                    active_server_row.set_title(&sel.name);
                                    active_server_row.set_subtitle(&tr.server_active_sub(
                                        &sel.location,
                                        sel.server_port.unwrap_or(443),
                                    ));
                                }

                                sub_status_row.set_subtitle(&tr.subscription_info_formatted(
                                    count, dl_bytes, exp_ts,
                                ));
                                rebuild_fn(search_entry.text().as_str());
                                toast_overlay
                                    .add_toast(adw::Toast::new(&tr.toast_servers_loaded(count)));
                                info!(
                                    target: "ui",
                                    "Server list updated: {} nodes (traffic: {})",
                                    count,
                                    format_bytes(dl_bytes)
                                );
                            }
                            Err(e) => {
                                error!(target: "ui", "Subscription refresh failed: {}", e);
                                toast_overlay
                                    .add_toast(adw::Toast::new(&tr.toast_update_error(&e)));
                            }
                        }
                    }
                    UiEvent::PingUpdated { node_id, ping_ms } => {
                        let remaining = {
                            let mut st = state.borrow_mut();
                            if let Some(node) = st.servers.iter_mut().find(|n| n.id == node_id) {
                                node.ping_ms = ping_ms;
                            }
                            if st.pending_pings > 0 {
                                st.pending_pings -= 1;
                            }
                            st.pending_pings
                        };
                        if let Some(row) = server_rows_map.borrow().get(&node_id) {
                            if let Some(node) =
                                state.borrow().servers.iter().find(|n| n.id == node_id)
                            {
                                let ping_str = match ping_ms {
                                    Some(ms) => format!("⚡ {} ms", ms),
                                    None => "⏱ Timeout".to_string(),
                                };
                                row.set_subtitle(
                                    &tr.server_location_sub(&node.location, &ping_str),
                                );
                            }
                        }
                        if remaining == 0 {
                            info!(target: "ping", "Completed TCP latency check for all servers");
                        }
                    }
                    UiEvent::ConnectFinished {
                        run_id,
                        node_name,
                        result,
                    } => {
                        let still_connecting =
                            state.borrow().status == VpnStatus::Connecting;
                        if !still_connecting {
                            if result.is_ok() {
                                warn!(target: "ui", "Connect completed after cancellation; stopping Xray");
                                let xray = state.borrow().xray.clone();
                                crate::tokio_rt().spawn_blocking(move || {
                                    xray.stop();
                                });
                            }
                            continue;
                        }

                        match result {
                            Ok(()) => {
                                state.borrow_mut().active_run_id = Some(run_id);
                                transition_vpn_status(
                                    &state,
                                    VpnStatus::Connected,
                                    &status_widgets,
                                );
                                toast_overlay.add_toast(adw::Toast::new(
                                    &tr.toast_connected_to(&node_name),
                                ));
                                info!(target: "ui", "VPN connected via '{}'", node_name);
                            }
                            Err(e) => {
                                state.borrow_mut().active_run_id = None;
                                error!(target: "ui", "Failed to start Xray core: {}", e);
                                transition_vpn_status(
                                    &state,
                                    VpnStatus::Error(e.clone()),
                                    &status_widgets,
                                );
                                toast_overlay
                                    .add_toast(adw::Toast::new(&tr.toast_start_error(&e)));
                            }
                        }
                    }
                    UiEvent::DisconnectFinished { node_switched } => {
                        state.borrow_mut().active_run_id = None;
                        transition_vpn_status(
                            &state,
                            VpnStatus::Disconnected,
                            &status_widgets,
                        );
                        if !node_switched {
                            toast_overlay
                                .add_toast(adw::Toast::new(tr.toast_vpn_disconnected()));
                        }
                        info!(target: "ui", "VPN disconnected cleanly");
                    }
                    UiEvent::XrayCrashed { run_id, reason } => {
                        let (is_active, disable_proxy) = {
                            let mut st = state.borrow_mut();
                            let matches_run = st.active_run_id == Some(run_id)
                                && matches!(
                                    st.status,
                                    VpnStatus::Connected | VpnStatus::Connecting
                                );
                            if matches_run {
                                st.active_run_id = None;
                            }
                            (matches_run, st.config.enable_system_proxy)
                        };

                        if is_active {
                            if disable_proxy {
                                crate::tokio_rt().spawn_blocking(move || {
                                    let _ = disable_system_proxy();
                                });
                            }
                            transition_vpn_status(
                                &state,
                                VpnStatus::Error(reason.clone()),
                                &status_widgets,
                            );
                            toast_overlay
                                .add_toast(adw::Toast::new(&tr.toast_start_error(&reason)));
                        }
                    }
                    UiEvent::LoggedOut => {
                        profile_frame.set_visible(false);
                        login_group.set_visible(true);
                        info!(target: "ui", "Signed out from HiroVPN account");
                    }
                    UiEvent::LanguageChanged(lang) => {
                        let tr_new = Tr::new(lang);
                        window.set_title(Some(tr_new.app_title()));
                        lang_btn.set_label(tr_new.lang_switch_btn());
                        lang_btn.set_tooltip_text(Some(tr_new.lang_switch_tooltip()));

                        page_dash.set_title(Some(tr_new.tab_vpn()));
                        page_servers.set_title(Some(tr_new.tab_servers()));
                        page_acc.set_title(Some(tr_new.tab_account()));
                        page_logs.set_title(Some(tr_new.tab_logs()));

                        active_server_group.set_title(tr_new.active_server());
                        change_server_btn.set_label(tr_new.btn_select());
                        if let Some(ref sel) = state.borrow().selected_node {
                            active_server_row.set_title(&sel.name);
                            active_server_row.set_subtitle(&tr_new.server_active_sub(
                                &sel.location,
                                sel.server_port.unwrap_or(443),
                            ));
                        } else {
                            active_server_row.set_title(tr_new.no_server_selected());
                            active_server_row.set_subtitle(tr_new.select_server_hint());
                        }

                        dashboard_devices_group.set_title(tr_new.devices_section());
                        dash_device_row.set_title(&tr_new.devices_count_title(
                            state.borrow().config.connected_devices,
                            state.borrow().config.max_devices,
                        ));
                        dash_device_row.set_subtitle(
                            &tr_new.devices_count_desc(state.borrow().config.max_devices),
                        );

                        plan_group.set_title(tr_new.plans_section_title());
                        plan_group.set_description(Some(tr_new.plans_section_desc()));
                        plan_combo.set_title(tr_new.current_plan_row());
                        let cur_plan = state.borrow().config.plan;
                        let new_model = gtk4::StringList::new(match lang {
                            Language::En => &plan_strings_en,
                            Language::Ru => &plan_strings_ru,
                        });
                        plan_combo.set_model(Some(&new_model));
                        plan_combo.set_selected(cur_plan.to_index());
                        plan_features_row.set_title(cur_plan.features(lang));

                        account_devices_group.set_title(tr_new.devices_section());
                        account_devices_group.set_description(Some(
                            &tr_new.devices_count_desc(state.borrow().config.max_devices),
                        ));
                        total_devices_row.set_title(&tr_new.devices_count_title(
                            state.borrow().config.connected_devices,
                            state.borrow().config.max_devices,
                        ));
                        total_devices_row.set_subtitle(&tr_new.plan_limit_subtitle(
                            cur_plan.name(lang),
                            state.borrow().config.max_devices,
                        ));
                        add_device_btn.set_label(tr_new.btn_add_device());
                        rebuild_device_rows();

                        platforms_group.set_title(tr_new.platforms_title());
                        platforms_group.set_description(Some(tr_new.platforms_desc()));
                        p_linux.set_subtitle(tr_new.platform_linux_sub());
                        p_android.set_subtitle(tr_new.platform_android_sub());
                        p_ios.set_subtitle(tr_new.platform_ios_sub());
                        p_win.set_subtitle(tr_new.platform_windows_sub());
                        p_mac.set_subtitle(tr_new.platform_mac_sub());
                        p_tv.set_subtitle(tr_new.platform_android_tv_sub());
                        p_appletv.set_subtitle(tr_new.platform_apple_tv_sub());

                        settings_group.set_title(tr_new.connection_settings());
                        proxy_switch_row.set_title(tr_new.gnome_system_proxy());
                        proxy_switch_row.set_subtitle(tr_new.gnome_proxy_subtitle());
                        ports_row.set_title(tr_new.proxy_ports());

                        search_entry.set_placeholder_text(Some(tr_new.search_placeholder()));
                        ping_all_btn.set_tooltip_text(Some(tr_new.tooltip_ping_all()));
                        refresh_servers_btn
                            .set_tooltip_text(Some(tr_new.tooltip_refresh_servers()));
                        servers_list_group.set_title(tr_new.available_servers());
                        servers_list_group
                            .set_description(Some(tr_new.available_servers_desc()));

                        profile_status_lbl.set_label(tr_new.account_active());
                        logout_btn.set_label(tr_new.btn_logout());
                        login_group.set_title(tr_new.account_title());
                        login_group.set_description(Some(tr_new.login_desc()));
                        browser_login_row.set_title(tr_new.browser_login_row());
                        browser_login_row.set_subtitle(tr_new.browser_login_subtitle());
                        open_login_btn.set_label(tr_new.btn_open_browser());
                        browser_account_row.set_title(tr_new.browser_account_row());
                        browser_account_row.set_subtitle(tr_new.browser_account_subtitle());
                        open_account_btn.set_label(tr_new.btn_open_browser());
                        paste_sub_btn.set_tooltip_text(Some(tr_new.tooltip_paste_sub()));

                        sub_pref_group.set_title(tr_new.sub_section_title());
                        sub_pref_group.set_description(Some(tr_new.sub_section_desc()));
                        sub_entry_row.set_title(tr_new.sub_url_title());
                        fetch_sub_row.set_title(tr_new.load_servers_row());
                        fetch_sub_row.set_subtitle(tr_new.load_servers_desc());
                        fetch_sub_btn.set_label(tr_new.btn_update());
                        sub_status_row.set_title(tr_new.subscription_status_title());

                        logs_title.set_label(tr_new.logs_title());
                        copy_logs_btn.set_label(tr_new.btn_copy());
                        clear_logs_btn.set_label(tr_new.btn_clear());

                        rebuild_fn(search_entry.text().as_str());

                        // Re-translate status UI without triggering notifications
                        {
                            let st = state.borrow();
                            let srv_name = st.selected_node.as_ref().map(|n| n.name.as_str());
                            render_status_ui(&st.status, srv_name, &tr_new, &status_widgets, &st.tray);
                        }

                        info!(target: "ui", "UI language switched to {:?}", lang);
                    }
                    UiEvent::DevicesUpdated => {
                        let st = state.borrow();
                        let tr_curr = Tr::new(st.config.language);
                        dash_device_row.set_title(&tr_curr.devices_count_title(
                            st.config.connected_devices,
                            st.config.max_devices,
                        ));
                        dash_device_row
                            .set_subtitle(&tr_curr.devices_count_desc(st.config.max_devices));
                        total_devices_row.set_title(&tr_curr.devices_count_title(
                            st.config.connected_devices,
                            st.config.max_devices,
                        ));
                        total_devices_row.set_subtitle(&tr_curr.plan_limit_subtitle(
                            st.config.plan.name(st.config.language),
                            st.config.max_devices,
                        ));
                        rebuild_device_rows();
                    }
                    UiEvent::TrayActivate => {
                        window.present();
                    }
                    UiEvent::TrayToggle => {
                        toggle_vpn_action();
                    }
                }
            }
        });
    }

    info!(target: "ui", "HiroVPN UI initialized");
    fetch_sub_action();

    window.connect_close_request({
        let state = state.clone();
        move |_| {
            info!(target: "ui", "Shutting down HiroVPN client...");
            let st = state.borrow();
            let was_active =
                matches!(st.status, VpnStatus::Connected | VpnStatus::Connecting);
            st.xray.stop();
            if was_active && st.config.enable_system_proxy {
                let _ = disable_system_proxy();
            }
            st.tray.stop();
            crate::logger::detach_ui_sender();
            glib::Propagation::Proceed
        }
    });

    window.present();
}
