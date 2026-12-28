mod profile;
mod view;

use bleoverip::{
    bridge::{Config, Device, Session, Status},
    protocol::Operation,
    transport,
};
use futures::future::{AbortHandle, Abortable};
use iced::{Element, Subscription, Task, Theme, window};
use profile::Profile;
use serde_json::Value;
use std::{sync::Arc, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Adapter,
    Explorer,
}
#[derive(Debug, Clone)]
enum Message {
    Mode(Mode),
    Host(String),
    Client(String),
    Port(String),
    Agent(String),
    Save,
    Connect,
    Disconnect,
    Refresh,
    Attach(Device),
    Detach,
    Tick,
    BridgeDone(Result<Status, String>),
    AdapterDone(Result<String, String>),
    Stopped(Result<(), String>),
    Scan,
    Select(String),
    Discover,
    Read,
    Write,
    Observe,
    Cancel,
    Service(String),
    Characteristic(String),
    PickCharacteristic(String, String),
    Value(String),
    ConfirmWrite,
    DismissWrite,
    CopyOutput,
    GattDone(u64, Result<Value, String>),
    Settings,
    Help,
    ExternalDone(Result<(), String>),
    Close(window::Id),
    Closed(window::Id),
}

struct App {
    profile: Profile,
    mode: Mode,
    session: Option<Arc<Session>>,
    adapters: Vec<Device>,
    attached: Option<String>,
    busy: bool,
    status: String,
    detail: String,
    devices: Vec<Value>,
    selected: Option<String>,
    services: Vec<Value>,
    service: String,
    characteristic: String,
    value: String,
    confirm_write: bool,
    output: String,
    abort: Option<AbortHandle>,
    generation: u64,
    closing: bool,
}
impl Default for App {
    fn default() -> Self {
        let (profile, error) = Profile::load();
        Self {
            profile,
            mode: Mode::Adapter,
            session: None,
            adapters: vec![],
            attached: None,
            busy: false,
            status: error.unwrap_or_else(|| "Ready to configure".into()),
            detail: "Add your SSH host and installed VirtualHere client path to begin.".into(),
            devices: vec![],
            selected: None,
            services: vec![],
            service: String::new(),
            characteristic: String::new(),
            value: String::new(),
            confirm_write: false,
            output: String::new(),
            abort: None,
            generation: 0,
            closing: false,
        }
    }
}

pub fn run() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title("BLEoverIP — Remote Bluetooth")
        .theme(Theme::TokyoNight)
        .window(window::Settings {
            size: iced::Size::new(1160., 820.),
            min_size: Some(iced::Size::new(960., 680.)),
            exit_on_close_request: false,
            ..Default::default()
        })
        .subscription(App::subscription)
        .centered()
        .run()
}
impl App {
    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(Duration::from_secs(5)).map(|_| Message::Tick),
            window::close_requests().map(Message::Close),
        ])
    }
    fn bridge_refresh(&mut self) -> Task<Message> {
        let Some(session) = self.session.clone() else {
            return Task::none();
        };
        self.busy = true;
        Task::perform(
            async move { session.refresh().await.map_err(|e| format!("{e:#}")) },
            Message::BridgeDone,
        )
    }
    fn operation(&mut self, operation: Operation) -> Task<Message> {
        if self.busy || self.session.is_some() {
            return Task::none();
        }
        if let Err(e) = operation.validate() {
            self.status = e.to_string();
            return Task::none();
        }
        self.busy = true;
        self.status = "Working on remote Bluetooth adapter…".into();
        let host = self.profile.host.trim().to_owned();
        let path = self.profile.agent.trim().to_owned();
        let (abort, registration) = AbortHandle::new_pair();
        self.abort = Some(abort);
        self.generation += 1;
        let id = self.generation;
        Task::perform(
            async move {
                // No read replay by default: some device reads consume state.
                let future = transport::execute(&host, &path, 0, 0, operation);
                match Abortable::new(future, registration).await {
                    Ok(result) => result.map_err(|e| format!("{e:#}")),
                    Err(_) => Err("Cancelled; a write may already have taken effect".into()),
                }
            },
            move |result| Message::GattDone(id, result),
        )
    }
    fn characteristic_operation(&mut self, kind: &str) -> Task<Message> {
        let Some(device) = self.selected.clone() else {
            self.status = "Select a scanned device first".into();
            return Task::none();
        };
        let (Ok(service), Ok(characteristic)) = (
            self.service.trim().parse(),
            self.characteristic.trim().parse(),
        ) else {
            self.status = "Enter a full service UUID and characteristic UUID".into();
            return Task::none();
        };
        let operation = match kind {
            "read" => Operation::Read {
                device,
                service,
                characteristic,
            },
            "write" => Operation::Write {
                device,
                service,
                characteristic,
                value: self.value.trim().to_owned(),
            },
            _ => Operation::Observe {
                device,
                service,
                characteristic,
                seconds: 10,
            },
        };
        self.operation(operation)
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        if self.closing && !matches!(message, Message::Closed(_)) {
            return Task::none();
        }
        match message {
            Message::Host(value) => self.profile.host = value,
            Message::Client(value) => self.profile.client = value,
            Message::Port(value) => self.profile.port = value,
            Message::Agent(value) => self.profile.agent = value,
            Message::Service(value) => self.service = value,
            Message::Characteristic(value) => self.characteristic = value,
            Message::PickCharacteristic(service, characteristic) => {
                self.service = service;
                self.characteristic = characteristic;
            }
            Message::CopyOutput => return iced::clipboard::write(self.output.clone()),
            Message::Value(value) => self.value = value,
            Message::Mode(mode) if !self.busy && self.session.is_none() => {
                self.mode = mode;
                self.status = "Ready".into();
                self.detail.clear();
            }
            Message::Mode(_) => {}
            Message::Save => {
                self.status = match self.profile.save() {
                    Ok(()) => "Connection profile saved locally".into(),
                    Err(e) => format!("Could not save profile: {e:#}"),
                }
            }
            Message::Connect if !self.busy && self.session.is_none() => {
                let Ok(remote_port) = self.profile.port.parse::<u16>() else {
                    self.status = "Port must be 1..65535".into();
                    return Task::none();
                };
                let config = Config {
                    host: self.profile.host.trim().into(),
                    client: self.profile.client.trim().into(),
                    remote_port,
                };
                match Session::new(config) {
                    Ok(session) => {
                        self.session = Some(session);
                        self.status = "Opening verified SSH tunnel…".into();
                        return self.bridge_refresh();
                    }
                    Err(e) => self.status = format!("{e:#}"),
                }
            }
            Message::Refresh | Message::Tick if !self.busy && self.session.is_some() => {
                return self.bridge_refresh();
            }
            Message::BridgeDone(result) => {
                self.busy = false;
                match result {
                    Ok(status) => {
                        self.adapters = status.devices;
                        self.attached = status.attached;
                        self.status = if self.attached.is_some() {
                            "Adapter imported by VirtualHere"
                        } else {
                            "Tunnel active · choose a Bluetooth USB adapter"
                        }
                        .into();
                        self.detail = status.detail;
                    }
                    Err(e) => {
                        self.status = "Connection needs attention · recovery enabled".into();
                        self.detail = e;
                        self.adapters.clear();
                        self.attached = None;
                    }
                }
            }
            Message::Attach(device) if !self.busy => {
                if let Some(session) = self.session.clone() {
                    self.busy = true;
                    self.status = "Requesting exclusive adapter access…".into();
                    return Task::perform(
                        async move { session.attach(device).await.map_err(|e| format!("{e:#}")) },
                        Message::AdapterDone,
                    );
                }
            }
            Message::Detach if !self.busy => {
                if let Some(session) = self.session.clone() {
                    self.busy = true;
                    return Task::perform(
                        async move {
                            session
                                .detach()
                                .await
                                .map(|_| "Adapter detached".into())
                                .map_err(|e| format!("{e:#}"))
                        },
                        Message::AdapterDone,
                    );
                }
            }
            Message::AdapterDone(result) => {
                self.busy = false;
                match result {
                    Ok(message) => {
                        self.status = message;
                        return self.bridge_refresh();
                    }
                    Err(error) => {
                        self.status = "Adapter operation failed".into();
                        self.detail = error;
                    }
                }
            }
            Message::Disconnect if !self.busy => {
                if let Some(session) = self.session.take() {
                    self.busy = true;
                    self.status = "Detaching and closing tunnel…".into();
                    return Task::perform(
                        async move { session.stop().await.map_err(|e| format!("{e:#}")) },
                        Message::Stopped,
                    );
                }
            }
            Message::Stopped(result) => {
                self.busy = false;
                self.adapters.clear();
                self.attached = None;
                self.status = result.map(|_| "Disconnected".into()).unwrap_or_else(|e| e);
                self.detail.clear();
            }
            Message::Scan => {
                self.devices.clear();
                self.selected = None;
                self.services.clear();
                return self.operation(Operation::Scan { seconds: 5 });
            }
            Message::Select(device) => {
                self.selected = Some(device);
                self.services.clear();
                self.service.clear();
                self.characteristic.clear();
                self.output.clear();
            }
            Message::Discover => {
                if let Some(device) = self.selected.clone() {
                    return self.operation(Operation::Connect { device });
                }
            }
            Message::Read => return self.characteristic_operation("read"),
            Message::Observe => return self.characteristic_operation("observe"),
            Message::Write => self.confirm_write = true,
            Message::DismissWrite => self.confirm_write = false,
            Message::ConfirmWrite => {
                self.confirm_write = false;
                return self.characteristic_operation("write");
            }
            Message::Cancel => {
                if let Some(abort) = self.abort.take() {
                    abort.abort();
                }
                self.generation += 1;
                self.busy = false;
                self.status = "Cancelled; verify device state if writing".into();
            }
            Message::GattDone(id, result) if id == self.generation => {
                self.busy = false;
                self.abort = None;
                match result {
                    Ok(value) => {
                        if let Some(devices) = value.as_array() {
                            self.devices = devices.clone();
                        }
                        if let Some(services) = value.get("services").and_then(Value::as_array) {
                            self.services = services.clone();
                        }
                        self.output = serde_json::to_string_pretty(&value).unwrap_or_default();
                        self.status = "Operation complete · remote BLE connection released".into();
                    }
                    Err(e) => {
                        self.status = "Operation failed".into();
                        self.output = e;
                    }
                }
            }
            Message::Settings => return external("ms-settings:bluetooth"),
            Message::Help => return external("https://www.virtualhere.com/usb_client_software"),
            Message::ExternalDone(Err(error)) => self.status = error,
            Message::Close(id) => {
                self.closing = true;
                if let Some(abort) = self.abort.take() {
                    abort.abort();
                }
                self.busy = true;
                self.status = "Closing and releasing remote adapter…".into();
                if let Some(session) = self.session.take() {
                    return Task::perform(
                        async move {
                            let _ = session.stop().await;
                            id
                        },
                        Message::Closed,
                    );
                }
                return window::close(id);
            }
            Message::Closed(id) => return window::close(id),
            _ => {}
        }
        Task::none()
    }
    fn view(&self) -> Element<'_, Message> {
        view::render(self)
    }
}

fn external(target: &'static str) -> Task<Message> {
    Task::perform(
        async move {
            #[cfg(windows)]
            {
                let mut command = tokio::process::Command::new("cmd");
                command.creation_flags(0x08000000);
                let status = command
                    .args(["/c", "start", "", target])
                    .status()
                    .await
                    .map_err(|e| e.to_string())?;
                if !status.success() {
                    return Err("Windows could not open this link".into());
                }
                Ok(())
            }
            #[cfg(not(windows))]
            {
                Err(format!("Open {target} on Windows"))
            }
        },
        Message::ExternalDone,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_operation_cannot_replace_new_results() {
        let mut app = App {
            generation: 2,
            output: "new result".into(),
            ..App::default()
        };
        let _ = app.update(Message::GattDone(1, Ok(serde_json::json!({"old": true}))));
        assert_eq!(app.output, "new result");
    }

    #[test]
    fn characteristic_selection_keeps_service_and_characteristic_together() {
        let mut app = App::default();
        let _ = app.update(Message::PickCharacteristic(
            "service".into(),
            "characteristic".into(),
        ));
        assert_eq!(app.service, "service");
        assert_eq!(app.characteristic, "characteristic");
    }

    #[test]
    fn closing_ignores_late_background_results() {
        let mut app = App {
            closing: true,
            busy: true,
            ..App::default()
        };
        let _ = app.update(Message::BridgeDone(Err("late failure".into())));
        assert!(app.busy);
        assert_ne!(app.detail, "late failure");
    }
}
