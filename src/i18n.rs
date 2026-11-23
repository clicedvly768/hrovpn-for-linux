use crate::types::Language;
use chrono::{DateTime, Utc};

#[derive(Clone, Copy)]
pub struct Tr {
    pub lang: Language,
}

impl Tr {
    pub fn new(lang: Language) -> Self {
        Self { lang }
    }

    pub fn app_title(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN - Xray Client",
            Language::Ru => "HiroVPN - Xray Клиент",
        }
    }

    pub fn lang_switch_btn(&self) -> &'static str {
        match self.lang {
            Language::En => "RU",
            Language::Ru => "EN",
        }
    }

    pub fn lang_switch_tooltip(&self) -> &'static str {
        match self.lang {
            Language::En => "Switch language to Russian",
            Language::Ru => "Переключить язык на английский",
        }
    }

    // Tabs
    pub fn tab_vpn(&self) -> &'static str {
        "VPN"
    }

    pub fn tab_servers(&self) -> &'static str {
        match self.lang {
            Language::En => "Servers",
            Language::Ru => "Серверы",
        }
    }

    pub fn tab_account(&self) -> &'static str {
        match self.lang {
            Language::En => "Account",
            Language::Ru => "Аккаунт",
        }
    }

    pub fn tab_logs(&self) -> &'static str {
        match self.lang {
            Language::En => "Logs",
            Language::Ru => "Логи",
        }
    }

    // Status Badges
    pub fn status_disconnected(&self) -> &'static str {
        match self.lang {
            Language::En => "● Disconnected",
            Language::Ru => "● Отключено",
        }
    }

    pub fn status_connecting(&self) -> &'static str {
        match self.lang {
            Language::En => "◌ Connecting...",
            Language::Ru => "◌ Подключение...",
        }
    }

    pub fn status_connected(&self) -> &'static str {
        match self.lang {
            Language::En => "● Protected",
            Language::Ru => "● Защищено",
        }
    }

    pub fn status_disconnecting(&self) -> &'static str {
        match self.lang {
            Language::En => "◌ Disconnecting...",
            Language::Ru => "◌ Отключение...",
        }
    }

    pub fn status_error(&self) -> &'static str {
        match self.lang {
            Language::En => "● Error",
            Language::Ru => "● Ошибка",
        }
    }

    // Dashboard Hero
    pub fn hero_ready(&self) -> &'static str {
        match self.lang {
            Language::En => "Ready to Connect",
            Language::Ru => "Готов к подключению",
        }
    }

    pub fn hero_ready_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "Select a server and click «Connect» to secure your traffic",
            Language::Ru => "Выберите сервер и нажмите «Подключиться» для защиты трафика",
        }
    }

    pub fn hero_connecting(&self) -> &'static str {
        match self.lang {
            Language::En => "Establishing Connection...",
            Language::Ru => "Установка соединения...",
        }
    }

    pub fn hero_connecting_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "Starting Xray core and verifying TLS Reality parameters...",
            Language::Ru => "Запуск ядра Xray и проверка параметров TLS Reality...",
        }
    }

    pub fn hero_connected(&self) -> &'static str {
        match self.lang {
            Language::En => "Connection Protected",
            Language::Ru => "Соединение защищено",
        }
    }

    pub fn hero_connected_desc(&self, server: &str) -> String {
        match self.lang {
            Language::En => format!("Traffic is securely encrypted via {}", server),
            Language::Ru => format!("Трафик защищен через {}", server),
        }
    }

    pub fn hero_failed(&self) -> &'static str {
        match self.lang {
            Language::En => "Connection Failed",
            Language::Ru => "Сбой подключения",
        }
    }

    pub fn btn_connect(&self) -> &'static str {
        match self.lang {
            Language::En => "Connect",
            Language::Ru => "Подключиться",
        }
    }

    pub fn btn_disconnect(&self) -> &'static str {
        match self.lang {
            Language::En => "Disconnect",
            Language::Ru => "Отключиться",
        }
    }

    pub fn btn_retry(&self) -> &'static str {
        match self.lang {
            Language::En => "Retry",
            Language::Ru => "Повторить",
        }
    }

    // Active Server Card
    pub fn active_server(&self) -> &'static str {
        match self.lang {
            Language::En => "Active Server",
            Language::Ru => "Активный сервер",
        }
    }

    pub fn no_server_selected(&self) -> &'static str {
        match self.lang {
            Language::En => "No server selected",
            Language::Ru => "Сервер не выбран",
        }
    }

    pub fn select_server_hint(&self) -> &'static str {
        match self.lang {
            Language::En => "Go to «Servers» tab to select a location",
            Language::Ru => "Перейдите на вкладку «Серверы» для выбора локации",
        }
    }

    pub fn btn_select(&self) -> &'static str {
        match self.lang {
            Language::En => "Select",
            Language::Ru => "Выбрать",
        }
    }

    // Devices Display
    pub fn devices_section(&self) -> &'static str {
        match self.lang {
            Language::En => "Connected Devices",
            Language::Ru => "Подключенные устройства",
        }
    }

    pub fn devices_count_title(&self, connected: u32, max: u32) -> String {
        match self.lang {
            Language::En => format!("Devices: {} / {} active", connected, max),
            Language::Ru => format!("Устройств: {} / {} активно", connected, max),
        }
    }

    pub fn devices_count_desc(&self, max: u32) -> String {
        match self.lang {
            Language::En => format!("This device (Linux) is registered • Plan limit: {} simultaneous devices", max),
            Language::Ru => format!("Это устройство (Linux) зарегистрировано • Лимит тарифа: {} устройств", max),
        }
    }

    pub fn device_this_pc(&self) -> &'static str {
        match self.lang {
            Language::En => "This PC (Linux Client)",
            Language::Ru => "Этот компьютер (Linux Клиент)",
        }
    }

    pub fn device_active_status(&self) -> &'static str {
        match self.lang {
            Language::En => "Active and Authorized",
            Language::Ru => "Активно и авторизовано",
        }
    }

    // Supported devices list from website
    pub fn platforms_title(&self) -> &'static str {
        match self.lang {
            Language::En => "Supported Devices (from HiroVPN Site)",
            Language::Ru => "Устройства HiroVPN (список с сайта)",
        }
    }

    pub fn platforms_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "All 7 client platforms available on hirovpn.com",
            Language::Ru => "Все 7 платформ клиентов с сайта hirovpn.com",
        }
    }

    pub fn platform_linux_sub(&self) -> &'static str {
        match self.lang {
            Language::En => "Debian/Ubuntu, Fedora, Arch • Native GTK4 Client (This device)",
            Language::Ru => "Debian/Ubuntu, Fedora, Arch • Нативный GTK4 клиент (Это устройство)",
        }
    }

    pub fn platform_android_sub(&self) -> &'static str {
        match self.lang {
            Language::En => "Google Play, AppGallery, APK • Phones and Tablets",
            Language::Ru => "Google Play, AppGallery, APK • Смартфоны и планшеты",
        }
    }

    pub fn platform_ios_sub(&self) -> &'static str {
        match self.lang {
            Language::En => "App Store • iPhone and iPad",
            Language::Ru => "App Store • iPhone и iPad",
        }
    }

    pub fn platform_windows_sub(&self) -> &'static str {
        match self.lang {
            Language::En => "Windows 10 / 11 • Official EXE Installer",
            Language::Ru => "Windows 10 / 11 • Официальный EXE установщик",
        }
    }

    pub fn platform_mac_sub(&self) -> &'static str {
        match self.lang {
            Language::En => "App Store, DMG • Apple Silicon & Intel Mac",
            Language::Ru => "App Store, DMG • Apple Silicon и Intel Mac",
        }
    }

    pub fn platform_android_tv_sub(&self) -> &'static str {
        match self.lang {
            Language::En => "Google Play, APK • Android TV & Google TV",
            Language::Ru => "Google Play, APK • Android TV и Google TV",
        }
    }

    pub fn platform_apple_tv_sub(&self) -> &'static str {
        match self.lang {
            Language::En => "tvOS App Store • Apple TV 4K / HD",
            Language::Ru => "tvOS App Store • Apple TV 4K / HD",
        }
    }

    pub fn btn_add_device(&self) -> &'static str {
        match self.lang {
            Language::En => "Add Device",
            Language::Ru => "Добавить устройство",
        }
    }

    pub fn add_device_title(&self) -> &'static str {
        match self.lang {
            Language::En => "Add New Device",
            Language::Ru => "Добавить новое устройство",
        }
    }

    pub fn add_device_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "Connect and authorize a new phone, PC, or TV on your account",
            Language::Ru => "Подключить и авторизовать новый телефон, ПК или ТВ в аккаунте",
        }
    }

    pub fn device_name_label(&self) -> &'static str {
        match self.lang {
            Language::En => "Device Name",
            Language::Ru => "Название устройства",
        }
    }

    pub fn device_name_placeholder(&self) -> &'static str {
        match self.lang {
            Language::En => "e.g. Work Laptop, My Phone",
            Language::Ru => "например: Рабочий ноутбук, Мой телефон",
        }
    }

    pub fn platform_label(&self) -> &'static str {
        match self.lang {
            Language::En => "Platform / OS",
            Language::Ru => "Платформа / ОС",
        }
    }

    // Subscription Plans & Limits
    pub fn plans_section_title(&self) -> &'static str {
        match self.lang {
            Language::En => "Subscription Plan & Device Limit",
            Language::Ru => "Тариф подписки и лимит устройств",
        }
    }

    pub fn plans_section_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN plans support up to 10 devices simultaneously (Legend plan)",
            Language::Ru => "Тарифы HiroVPN поддерживают до 10 устройств одновременно (тариф Легенда)",
        }
    }

    pub fn current_plan_row(&self) -> &'static str {
        match self.lang {
            Language::En => "Active Plan",
            Language::Ru => "Текущий тариф",
        }
    }

    pub fn plan_limit_subtitle(&self, plan_name: &str, limit: u32) -> String {
        match self.lang {
            Language::En => format!("Plan: {} • Active session limit: up to {} devices", plan_name, limit),
            Language::Ru => format!("Тариф: {} • Лимит сессий: до {} устройств", plan_name, limit),
        }
    }

    pub fn plan_updated_toast(&self, plan_name: &str, limit: u32) -> String {
        match self.lang {
            Language::En => format!("Plan updated: {} (Limit: up to {} devices)", plan_name, limit),
            Language::Ru => format!("Тариф обновлён: {} (Лимит: до {} устройств)", plan_name, limit),
        }
    }

    pub fn device_limit_reached(&self, count: u32, max: u32) -> String {
        match self.lang {
            Language::En => {
                if max < 10 {
                    format!("Device limit reached ({}/{}). Upgrade to Legend plan (up to 10 devices) or disconnect a device.", count, max)
                } else {
                    format!("Maximum account limit reached ({}/10 devices). Disconnect an existing device first.", count)
                }
            }
            Language::Ru => {
                if max < 10 {
                    format!("Достигнут лимит устройств ({}/{}). Перейдите на тариф Легенда (до 10 устройств) или отключите устройство.", count, max)
                } else {
                    format!("Достигнут максимальный лимит аккаунта ({}/10 устройств). Сначала отключите ненужное устройство.", count)
                }
            }
        }
    }

    pub fn device_added_toast(&self, name: &str) -> String {
        match self.lang {
            Language::En => format!("Device added: {}", name),
            Language::Ru => format!("Устройство добавлено: {}", name),
        }
    }

    pub fn device_removed_toast(&self, name: &str) -> String {
        match self.lang {
            Language::En => format!("Device removed: {}", name),
            Language::Ru => format!("Устройство удалено: {}", name),
        }
    }

    pub fn btn_cancel(&self) -> &'static str {
        match self.lang {
            Language::En => "Cancel",
            Language::Ru => "Отмена",
        }
    }

    pub fn btn_add(&self) -> &'static str {
        match self.lang {
            Language::En => "Add",
            Language::Ru => "Добавить",
        }
    }

    // Connection Settings
    pub fn connection_settings(&self) -> &'static str {
        match self.lang {
            Language::En => "Connection Settings",
            Language::Ru => "Параметры соединения",
        }
    }

    pub fn gnome_system_proxy(&self) -> &'static str {
        match self.lang {
            Language::En => "GNOME System Proxy",
            Language::Ru => "Системный прокси GNOME",
        }
    }

    pub fn gnome_proxy_subtitle(&self) -> &'static str {
        match self.lang {
            Language::En => "Automatically route all system traffic through Xray proxy",
            Language::Ru => "Автоматически направлять весь трафик системы через Xray",
        }
    }

    pub fn proxy_ports(&self) -> &'static str {
        match self.lang {
            Language::En => "Local Proxy Ports",
            Language::Ru => "Локальные порты прокси",
        }
    }

    // Servers Tab
    pub fn search_placeholder(&self) -> &'static str {
        match self.lang {
            Language::En => "Search server by country or name...",
            Language::Ru => "Поиск сервера по стране или названию...",
        }
    }

    pub fn tooltip_ping_all(&self) -> &'static str {
        match self.lang {
            Language::En => "Measure ping latency to all servers",
            Language::Ru => "Проверить пинг всех серверов",
        }
    }

    pub fn tooltip_refresh_servers(&self) -> &'static str {
        match self.lang {
            Language::En => "Refresh server list from subscription",
            Language::Ru => "Обновить список серверов из подписки",
        }
    }

    pub fn available_servers(&self) -> &'static str {
        match self.lang {
            Language::En => "Available Servers",
            Language::Ru => "Доступные серверы",
        }
    }

    pub fn available_servers_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "Click on any server to select it for connection",
            Language::Ru => "Нажмите на сервер, чтобы выбрать его для подключения",
        }
    }

    pub fn total_servers(&self, count: usize) -> String {
        match self.lang {
            Language::En => format!("Total servers: {}", count),
            Language::Ru => format!("Всего серверов: {}", count),
        }
    }

    pub fn server_location_sub(&self, location: &str, ping_str: &str) -> String {
        match self.lang {
            Language::En => format!("Location: {}  |  {}", location, ping_str),
            Language::Ru => format!("Локация: {}  |  {}", location, ping_str),
        }
    }

    pub fn server_active_sub(&self, location: &str, port: u16) -> String {
        match self.lang {
            Language::En => format!("Location: {}  |  Port: {}", location, port),
            Language::Ru => format!("Локация: {}  |  Порт: {}", location, port),
        }
    }

    pub fn no_servers_found(&self) -> &'static str {
        match self.lang {
            Language::En => "No servers found",
            Language::Ru => "Ничего не найдено",
        }
    }

    pub fn try_different_query(&self) -> &'static str {
        match self.lang {
            Language::En => "Try changing your search query",
            Language::Ru => "Попробуйте изменить поисковый запрос",
        }
    }

    // Account Tab
    pub fn account_title(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN Account Login",
            Language::Ru => "Вход в аккаунт HiroVPN",
        }
    }

    pub fn login_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "Enter your email to receive a 6-digit one-time code to sign in",
            Language::Ru => "Введите ваш email для получения 6-значного кода подтверждения",
        }
    }

    pub fn email_label(&self) -> &'static str {
        match self.lang {
            Language::En => "Email Address",
            Language::Ru => "Email адрес",
        }
    }

    pub fn send_code_row(&self) -> &'static str {
        match self.lang {
            Language::En => "Send Confirmation Code",
            Language::Ru => "Отправить код подтверждения",
        }
    }

    pub fn send_code_subtitle(&self) -> &'static str {
        match self.lang {
            Language::En => "A 6-digit code will be sent to your email (check Spam folder)",
            Language::Ru => "Код придет на указанную почту (проверьте папку Спам)",
        }
    }

    pub fn btn_get_code(&self) -> &'static str {
        match self.lang {
            Language::En => "Get Code",
            Language::Ru => "Получить код",
        }
    }

    pub fn otp_code_label(&self) -> &'static str {
        match self.lang {
            Language::En => "Confirmation Code (6 digits)",
            Language::Ru => "Код из письма (6 цифр)",
        }
    }

    pub fn verify_login_row(&self) -> &'static str {
        match self.lang {
            Language::En => "Verify and Sign In",
            Language::Ru => "Подтвердить и войти",
        }
    }

    pub fn verify_login_subtitle(&self) -> &'static str {
        match self.lang {
            Language::En => "Complete sign-in and synchronize your subscription servers",
            Language::Ru => "Завершить авторизацию и синхронизировать серверы",
        }
    }

    pub fn btn_sign_in(&self) -> &'static str {
        match self.lang {
            Language::En => "Sign In",
            Language::Ru => "Войти",
        }
    }

    pub fn btn_logout(&self) -> &'static str {
        match self.lang {
            Language::En => "Sign Out",
            Language::Ru => "Выйти",
        }
    }

    pub fn account_active(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN Account Active",
            Language::Ru => "Аккаунт HiroVPN активен",
        }
    }

    pub fn sub_section_title(&self) -> &'static str {
        match self.lang {
            Language::En => "Personal Subscription",
            Language::Ru => "Персональная подписка",
        }
    }

    pub fn sub_section_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN Xray subscription link and configuration",
            Language::Ru => "Ссылка на конфигурацию серверов HiroVPN Xray",
        }
    }

    pub fn sub_url_title(&self) -> &'static str {
        match self.lang {
            Language::En => "Subscription URL / Key",
            Language::Ru => "URL подписки / Ключ",
        }
    }

    pub fn load_servers_row(&self) -> &'static str {
        match self.lang {
            Language::En => "Fetch Servers",
            Language::Ru => "Загрузить серверы",
        }
    }

    pub fn load_servers_desc(&self) -> &'static str {
        match self.lang {
            Language::En => "Update server configurations from the link above",
            Language::Ru => "Обновить конфигурации серверов по ссылке выше",
        }
    }

    pub fn btn_update(&self) -> &'static str {
        match self.lang {
            Language::En => "Update",
            Language::Ru => "Обновить",
        }
    }

    pub fn subscription_status_title(&self) -> &'static str {
        match self.lang {
            Language::En => "Subscription Status",
            Language::Ru => "Статус подписки",
        }
    }

    pub fn subscription_info_formatted(&self, nodes: usize, download_bytes: u64, expire_ts: Option<i64>) -> String {
        let size_str = format_bytes(download_bytes);
        let expire_str = match expire_ts {
            Some(ts) => format_timestamp(ts),
            None => match self.lang {
                Language::En => "Unlimited / Active".to_string(),
                Language::Ru => "Не ограничен / Активна".to_string(),
            },
        };

        match self.lang {
            Language::En => format!("{} servers | Used: {} | Valid until: {}", nodes, size_str, expire_str),
            Language::Ru => format!("Серверов: {} | Использовано: {} | До: {}", nodes, size_str, expire_str),
        }
    }

    // Logs Tab
    pub fn logs_title(&self) -> &'static str {
        match self.lang {
            Language::En => "Xray Core Logs",
            Language::Ru => "Логи ядра Xray",
        }
    }

    pub fn btn_copy(&self) -> &'static str {
        match self.lang {
            Language::En => "Copy",
            Language::Ru => "Копировать",
        }
    }

    pub fn btn_clear(&self) -> &'static str {
        match self.lang {
            Language::En => "Clear",
            Language::Ru => "Очистить",
        }
    }

    // Toasts
    pub fn toast_empty_servers(&self) -> &'static str {
        match self.lang {
            Language::En => "Server list is empty",
            Language::Ru => "Список серверов пуст",
        }
    }

    pub fn toast_pinging(&self) -> &'static str {
        match self.lang {
            Language::En => "Measuring ping to servers...",
            Language::Ru => "Измерение пинга серверов...",
        }
    }

    pub fn toast_logs_copied(&self) -> &'static str {
        match self.lang {
            Language::En => "Logs copied to clipboard",
            Language::Ru => "Логи скопированы в буфер обмена",
        }
    }

    pub fn toast_vpn_disconnected(&self) -> &'static str {
        match self.lang {
            Language::En => "VPN disconnected",
            Language::Ru => "VPN отключен",
        }
    }

    pub fn toast_select_server_first(&self) -> &'static str {
        match self.lang {
            Language::En => "Please select a server on the «Servers» tab first",
            Language::Ru => "Сначала выберите сервер на вкладке «Серверы»",
        }
    }

    pub fn toast_connected_to(&self, server: &str) -> String {
        match self.lang {
            Language::En => format!("Connected to {}", server),
            Language::Ru => format!("Подключено к {}", server),
        }
    }

    pub fn toast_start_error(&self, err: &str) -> String {
        match self.lang {
            Language::En => format!("Startup error: {}", err),
            Language::Ru => format!("Ошибка запуска: {}", err),
        }
    }

    pub fn toast_refreshing_servers(&self) -> &'static str {
        match self.lang {
            Language::En => "Updating servers...",
            Language::Ru => "Обновление серверов...",
        }
    }

    pub fn toast_servers_loaded(&self, count: usize) -> String {
        match self.lang {
            Language::En => format!("Loaded {} servers", count),
            Language::Ru => format!("Загружено серверов: {}", count),
        }
    }

    pub fn toast_update_error(&self, err: &str) -> String {
        match self.lang {
            Language::En => format!("Update error: {}", err),
            Language::Ru => format!("Ошибка обновления: {}", err),
        }
    }

    pub fn toast_enter_email(&self) -> &'static str {
        match self.lang {
            Language::En => "Please enter your email",
            Language::Ru => "Введите ваш email",
        }
    }

    pub fn toast_sending_code(&self) -> &'static str {
        match self.lang {
            Language::En => "Sending confirmation code...",
            Language::Ru => "Отправка кода на email...",
        }
    }

    pub fn toast_code_sent(&self) -> &'static str {
        match self.lang {
            Language::En => "Code sent! Check your inbox and spam folder",
            Language::Ru => "Код отправлен! Проверьте входящие и папку Спам",
        }
    }

    pub fn toast_enter_code(&self) -> &'static str {
        match self.lang {
            Language::En => "Please enter the code from the email",
            Language::Ru => "Введите код из письма",
        }
    }

    pub fn toast_verifying_code(&self) -> &'static str {
        match self.lang {
            Language::En => "Verifying code...",
            Language::Ru => "Проверка кода...",
        }
    }

    pub fn toast_welcome(&self, email: &str) -> String {
        match self.lang {
            Language::En => format!("Welcome, {}!", email),
            Language::Ru => format!("Добро пожаловать, {}!", email),
        }
    }

    pub fn toast_login_error(&self, err: &str) -> String {
        match self.lang {
            Language::En => format!("Login error: {}", err),
            Language::Ru => format!("Ошибка входа: {}", err),
        }
    }

    pub fn toast_logged_out(&self) -> &'static str {
        match self.lang {
            Language::En => "You have signed out",
            Language::Ru => "Вы вышли из аккаунта",
        }
    }

    pub fn notif_connected_title(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN Connected",
            Language::Ru => "HiroVPN подключен",
        }
    }

    pub fn notif_connected_body(&self, server: &str) -> String {
        match self.lang {
            Language::En => format!("Protected and encrypted via {}", server),
            Language::Ru => format!("Защищенное соединение через {}", server),
        }
    }

    pub fn notif_disconnected_title(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN Disconnected",
            Language::Ru => "HiroVPN отключен",
        }
    }

    pub fn notif_disconnected_body(&self) -> &'static str {
        match self.lang {
            Language::En => "VPN connection closed. Traffic is no longer routed through proxy.",
            Language::Ru => "VPN отключен. Трафик больше не маршрутизируется через прокси.",
        }
    }

    pub fn notif_error_title(&self) -> &'static str {
        match self.lang {
            Language::En => "HiroVPN Connection Failed",
            Language::Ru => "Сбой подключения HiroVPN",
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * KB;
    const GB: f64 = 1024.0 * MB;
    const TB: f64 = 1024.0 * GB;

    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn format_timestamp(ts: i64) -> String {
    if let Some(dt) = DateTime::<Utc>::from_timestamp(ts, 0) {
        dt.format("%Y-%m-%d").to_string()
    } else {
        "Unknown".to_string()
    }
}
