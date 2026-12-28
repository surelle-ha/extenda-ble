use super::{App, Message, Mode};
use iced::{
    Color, Element, Fill, Length,
    widget::{self, button, column, container, row, scrollable, text, text_input},
};

const MUTED: Color = Color::from_rgb(0.61, 0.66, 0.76);
const ACCENT: Color = Color::from_rgb(0.35, 0.83, 0.87);
use iced::widget::rule::horizontal as horizontal_rule;

fn label(value: &str) -> iced::widget::Text<'_> {
    text(value).size(12).color(MUTED)
}
fn field<'a>(
    name: &'a str,
    placeholder: &'a str,
    value: &'a str,
    message: fn(String) -> Message,
    enabled: bool,
) -> Element<'a, Message> {
    column![
        label(name),
        text_input(placeholder, value)
            .on_input_maybe(enabled.then_some(message))
            .padding(10)
            .size(14)
    ]
    .spacing(5)
    .into()
}
fn action<'a>(name: &'a str, message: Message, enabled: bool) -> iced::widget::Button<'a, Message> {
    button(text(name).size(14))
        .padding([9, 14])
        .on_press_maybe(enabled.then_some(message))
}

pub(super) fn render(app: &App) -> Element<'_, Message> {
    let editable = !app.busy && app.session.is_none();
    let navigation = column![
        text("BLEoverIP").size(27).color(ACCENT),
        label("REMOTE BLUETOOTH / WINDOWS"),
        horizontal_rule(1),
        action(
            "01   Windows adapter",
            Message::Mode(Mode::Adapter),
            editable
        )
        .width(Fill)
        .style(if app.mode == Mode::Adapter {
            button::primary
        } else {
            button::secondary
        }),
        action("02   BLE explorer", Message::Mode(Mode::Explorer), editable)
            .width(Fill)
            .style(if app.mode == Mode::Explorer {
                button::primary
            } else {
                button::secondary
            }),
        text("Connection").size(18),
        field(
            "SSH HOST",
            "user@100.x.y.z or SSH alias",
            &app.profile.host,
            Message::Host,
            editable
        ),
        text("Uses your SSH keys and verified known_hosts. Password prompts are disabled.")
            .size(12)
            .color(MUTED),
    ]
    .spacing(14);
    let navigation = match app.mode {
        Mode::Adapter => navigation
            .push(field("VIRTUALHERE CLIENT EXE", "C:\\Tools\\vhui64.exe", &app.profile.client, Message::Client, editable))
            .push(field("REMOTE USB SERVER PORT", "7575", &app.profile.port, Message::Port, editable))
            .push(text("Install and start the VirtualHere client first. Its Windows driver supplies the virtual USB adapter.").size(12).color(MUTED))
            .push(action("VirtualHere downloads ↗", Message::Help, true).style(button::text)),
        Mode::Explorer => navigation
            .push(field("REMOTE AGENT PATH (LINUX / MACOS)", "/usr/local/bin/bleoverip", &app.profile.agent, Message::Agent, editable))
            .push(text("Install the CLI on the remote host. The explorer connects directly to its BLE adapter.").size(12).color(MUTED)),
    }.push(action("Save connection profile", Message::Save, editable).style(button::secondary));

    let content = match app.mode {
        Mode::Adapter => adapter(app),
        Mode::Explorer => explorer(app),
    };
    let footer = container(
        column![
            text(&app.status)
                .size(15)
                .color(if app.busy { ACCENT } else { Color::WHITE }),
            text(&app.detail).size(12).color(MUTED),
        ]
        .spacing(5),
    )
    .padding(16)
    .width(Fill)
    .style(container::rounded_box);
    row![
        container(scrollable(navigation))
            .padding(22)
            .width(310)
            .height(Fill)
            .style(container::rounded_box),
        container(column![scrollable(content).height(Fill), footer].spacing(16))
            .padding(24)
            .width(Fill)
            .height(Fill),
    ]
    .height(Fill)
    .into()
}

fn adapter(app: &App) -> Element<'_, Message> {
    let connected = app.session.is_some();
    let free = !app.busy;
    let mut content = column![
        label("WINDOWS ADAPTER"),
        text("Bring the remote radio here.").size(30),
        text("Import a USB Bluetooth adapter from Canada, then pair nearby remote devices in Windows Bluetooth settings.").size(15).color(MUTED),
        row![
            action(if app.busy { "Working…" } else { "Connect tunnel" }, Message::Connect, free && !connected),
            action("Refresh", Message::Refresh, free && connected).style(button::secondary),
            action("Disconnect", Message::Disconnect, free && connected).style(button::danger),
        ].spacing(10),
        horizontal_rule(1),
        text("Remote USB adapters").size(20),
    ].spacing(16);
    if app.adapters.is_empty() {
        content = content.push(container(column![
            text(if connected { "No adapters reported yet" } else { "Your remote adapter will appear here" }).size(20),
            text(if connected { "Discovery can take 5–15 seconds. Check the USB server and its loopback port on the remote machine." } else { "Use a dedicated USB Bluetooth dongle on the remote machine. Start its VirtualHere USB server, then connect the SSH tunnel." }).size(14).color(MUTED),
        ].spacing(10)).padding(24).width(Fill).style(container::rounded_box));
    }
    for device in &app.adapters {
        let imported = app.attached.as_deref() == Some(&device.address);
        content = content.push(
            container(
                row![
                    column![
                        text(&device.name).size(17),
                        text(&device.address).size(12).color(MUTED)
                    ]
                    .spacing(4)
                    .width(Fill),
                    action(
                        if imported {
                            "Imported"
                        } else {
                            "Use in Windows"
                        },
                        Message::Attach(device.clone()),
                        free && !imported && app.attached.is_none()
                    ),
                ]
                .spacing(12)
                .align_y(iced::Center),
            )
            .padding(16)
            .width(Fill)
            .style(container::rounded_box),
        );
    }
    content = content.push(
        row![
            action("Open Bluetooth settings ↗", Message::Settings, true).style(button::secondary),
            action("Detach adapter", Message::Detach, free && connected).style(button::secondary),
        ]
        .spacing(10),
    );
    content = content.push(horizontal_rule(1)).push(text("Before you attach").size(18))
        .push(text("01   Select only your dedicated Bluetooth USB adapter. Importing gives this PC exclusive access.\n\n02   The remote USB server must accept localhost connections on the port shown. Keep that port blocked from external networks.\n\n03   Windows must have a compatible Bluetooth driver. After import, choose Add device in Bluetooth settings. Devices are still physically near the remote radio.").size(14).color(MUTED))
        .push(text("Automatic recovery checks the tunnel every 5 seconds and retries with up to 30 seconds between attempts. Bluetooth connections may need pairing or reconnection after a network interruption.").size(12).color(MUTED));
    content.into()
}

fn explorer(app: &App) -> Element<'_, Message> {
    let enabled = !app.busy;
    let mut devices = column![text("Devices near the remote machine").size(18)].spacing(8);
    if app.devices.is_empty() {
        devices = devices.push(
            text("Scan to discover advertising BLE devices.")
                .size(14)
                .color(MUTED),
        );
    }
    for device in &app.devices {
        let id = device
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let name = device
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Unnamed peripheral");
        let rssi = device
            .get("rssi")
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".into());
        devices = devices.push(
            button(
                column![
                    text(name).size(16),
                    text(format!("{id}   ·   {rssi} dBm")).size(12)
                ]
                .spacing(4),
            )
            .on_press_maybe(enabled.then_some(Message::Select(id.into())))
            .width(Fill)
            .padding(12)
            .style(if app.selected.as_deref() == Some(id) {
                button::primary
            } else {
                button::secondary
            }),
        );
    }
    let mut content = column![
        label("BLE EXPLORER"), text("Scan. Inspect. Exchange.").size(30),
        text("Direct GATT access through the remote Rust agent. Each operation releases its BLE connection when finished.").size(15).color(MUTED),
        row![action("Scan for 5 seconds", Message::Scan, enabled), action("Discover services", Message::Discover, enabled && app.selected.is_some()).style(button::secondary), action("Cancel", Message::Cancel, app.busy).style(button::danger)].spacing(10),
        devices,
    ].spacing(16);
    if !app.services.is_empty() {
        let mut services = column![text("Discovered GATT characteristics").size(18)].spacing(6);
        for service in &app.services {
            if let Some(chars) = service.get("characteristics").and_then(|v| v.as_array()) {
                let service_id = service
                    .get("uuid")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                services = services.push(text(service_id).size(12).color(ACCENT));
                for c in chars {
                    let uuid = c.get("uuid").and_then(|v| v.as_str()).unwrap_or_default();
                    let properties = c
                        .get("properties")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    // Selecting a characteristic fills both UUID fields atomically.
                    services = services.push(
                        button(text(format!("{uuid}   {properties}")).size(12))
                            .padding(8)
                            .on_press_maybe(enabled.then_some(Message::PickCharacteristic(
                                service_id.into(),
                                uuid.into(),
                            )))
                            .style(button::secondary),
                    );
                }
            }
        }
        content = content.push(services);
    }
    content = content
        .push(horizontal_rule(1))
        .push(text("Characteristic access").size(18))
        .push(field(
            "SERVICE UUID",
            "00000000-0000-0000-0000-000000000000",
            &app.service,
            Message::Service,
            enabled,
        ))
        .push(field(
            "CHARACTERISTIC UUID",
            "00000000-0000-0000-0000-000000000000",
            &app.characteristic,
            Message::Characteristic,
            enabled,
        ))
        .push(field(
            "WRITE VALUE (HEX BYTES)",
            "010203",
            &app.value,
            Message::Value,
            enabled,
        ))
        .push(
            row![
                action("Read", Message::Read, enabled && app.selected.is_some()),
                action(
                    "Observe for 10 seconds",
                    Message::Observe,
                    enabled && app.selected.is_some()
                )
                .style(button::secondary),
                action("Write…", Message::Write, enabled && app.selected.is_some())
                    .style(button::danger)
            ]
            .spacing(10),
        );
    if app.confirm_write {
        content = content.push(container(column![
            text("Send this write to the remote peripheral?").size(16),
            text(format!("Hex: {}\nWrites are sent once. If interrupted, check device state before retrying.", app.value)).size(13),
            row![action("Send write once", Message::ConfirmWrite, enabled).style(button::danger), action("Cancel write", Message::DismissWrite, true).style(button::secondary)].spacing(10),
        ].spacing(10)).padding(16).style(container::rounded_box));
    }
    if !app.output.is_empty() {
        content = content
            .push(
                row![
                    text("Last response").size(18),
                    widget::Space::new().width(Fill),
                    action("Copy", Message::CopyOutput, true).style(button::text)
                ]
                .align_y(iced::Center),
            )
            .push(
                container(text(&app.output).font(iced::Font::MONOSPACE).size(12))
                    .padding(16)
                    .width(Length::Fill)
                    .style(container::rounded_box),
            );
    }
    content.into()
}
