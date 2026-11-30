//! Device I/O: find/open/reconnect, input reader, coalescing output writer.
//!
//! Timing facts that shape this (protocol.md 3.3): the device accepts an LED
//! write about every 12-16 ms and a display write about every 37-40 ms, and
//! hidapi writes block until accepted. So output runs on its own thread with
//! its own handle, always sends the *latest* desired state (never a queue),
//! LEDs before display, one display half per write.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use crossbeam_channel::Sender;
use hidapi::{HidApi, HidDevice};
use parking_lot::{Condvar, Mutex};
use serde::Serialize;

use crate::display::Framebuffer;
use crate::protocol::{self, InputDecoder, InputEvent, LED_COUNT};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DeviceStatus {
    /// No Mikro MK3 HID interface present.
    Searching,
    Connected { serial: String },
    /// Present but could not be opened (another program has it exclusively?).
    Busy { error: String },
}

#[derive(Debug, Clone)]
pub enum DeviceMsg {
    Status(DeviceStatus),
    Input(InputEvent),
}

struct OutState {
    leds: [u8; LED_COUNT],
    fb: Framebuffer,
    sent_leds: Option<[u8; LED_COUNT]>,
    sent_halves: [Option<[u8; 256]>; 2],
    /// Writer must exit (device gone or shutdown).
    stop: bool,
}

struct Shared {
    out: Mutex<OutState>,
    cv: Condvar,
    shutdown: AtomicBool,
}

/// Handle to the device thread. Cheap to clone the setters' target.
pub struct Device {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Device {
    pub fn spawn(tx: Sender<DeviceMsg>) -> Device {
        let shared = Arc::new(Shared {
            out: Mutex::new(OutState {
                leds: [0; LED_COUNT],
                fb: Framebuffer::default(),
                sent_leds: None,
                sent_halves: [None, None],
                stop: false,
            }),
            cv: Condvar::new(),
            shutdown: AtomicBool::new(false),
        });
        let s2 = shared.clone();
        let thread = std::thread::Builder::new()
            .name("mikro-device".into())
            .spawn(move || supervisor(s2, tx))
            .expect("spawn device thread");
        Device { shared, thread: Some(thread) }
    }

    /// Set desired LED state. Cheap; the writer coalesces.
    pub fn set_leds(&self, leds: [u8; LED_COUNT]) {
        let mut o = self.shared.out.lock();
        if o.leds != leds {
            o.leds = leds;
            self.shared.cv.notify_all();
        }
    }

    /// Set desired display content. Cheap; the writer coalesces.
    pub fn set_display(&self, fb: &Framebuffer) {
        let mut o = self.shared.out.lock();
        if o.fb != *fb {
            o.fb = fb.clone();
            self.shared.cv.notify_all();
        }
    }

    /// Blank LEDs and display, give the writer a moment to flush, stop threads.
    pub fn shutdown(mut self) {
        self.set_leds([0; LED_COUNT]);
        self.set_display(&Framebuffer::default());
        let deadline = std::time::Instant::now() + Duration::from_millis(400);
        while std::time::Instant::now() < deadline {
            let o = self.shared.out.lock();
            let flushed = o.sent_leds == Some(o.leds) && o.sent_halves.iter().all(|h| h.is_some());
            drop(o);
            if flushed {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.shared.shutdown.store(true, Ordering::SeqCst);
        self.shared.cv.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn find_path(api: &mut HidApi) -> Option<(std::ffi::CString, String)> {
    let _ = api.refresh_devices();
    api.device_list()
        .find(|d| d.vendor_id() == protocol::VID && d.product_id() == protocol::PID
            && (d.usage_page() == protocol::USAGE_PAGE || d.interface_number() == 0))
        .map(|d| (d.path().to_owned(), d.serial_number().unwrap_or("").to_string()))
}

fn supervisor(shared: Arc<Shared>, tx: Sender<DeviceMsg>) {
    let mut api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            let _ = tx.send(DeviceMsg::Status(DeviceStatus::Busy { error: format!("hidapi init failed: {e}") }));
            return;
        }
    };
    let mut last_status: Option<DeviceStatus> = None;
    let send_status = |s: DeviceStatus, last: &mut Option<DeviceStatus>| {
        if last.as_ref() != Some(&s) {
            *last = Some(s.clone());
            let _ = tx.send(DeviceMsg::Status(s));
        }
    };

    while !shared.shutdown.load(Ordering::SeqCst) {
        let Some((path, serial)) = find_path(&mut api) else {
            send_status(DeviceStatus::Searching, &mut last_status);
            sleep_unless_shutdown(&shared, Duration::from_millis(1000));
            continue;
        };
        let opened = api.open_path(&path).and_then(|r| api.open_path(&path).map(|w| (r, w)));
        let (reader, writer) = match opened {
            Ok(p) => p,
            Err(e) => {
                send_status(DeviceStatus::Busy { error: e.to_string() }, &mut last_status);
                sleep_unless_shutdown(&shared, Duration::from_millis(2000));
                continue;
            }
        };
        send_status(DeviceStatus::Connected { serial }, &mut last_status);
        log::info!("Mikro MK3 connected");

        // Fresh connection: force a full resend of LEDs and display.
        {
            let mut o = shared.out.lock();
            o.sent_leds = None;
            o.sent_halves = [None, None];
            o.stop = false;
        }
        let writer_failed = Arc::new(AtomicBool::new(false));
        let wt = {
            let (s, f) = (shared.clone(), writer_failed.clone());
            std::thread::Builder::new()
                .name("mikro-writer".into())
                .spawn(move || writer_loop(writer, s, f))
                .expect("spawn writer")
        };

        read_loop(&reader, &shared, &writer_failed, &tx);

        {
            let mut o = shared.out.lock();
            o.stop = true;
            shared.cv.notify_all();
        }
        let _ = wt.join();
        drop(reader);
        log::info!("Mikro MK3 disconnected");
        if !shared.shutdown.load(Ordering::SeqCst) {
            send_status(DeviceStatus::Searching, &mut last_status);
            sleep_unless_shutdown(&shared, Duration::from_millis(500));
        }
    }
}

fn read_loop(dev: &HidDevice, shared: &Shared, writer_failed: &AtomicBool, tx: &Sender<DeviceMsg>) {
    let mut decoder = InputDecoder::default();
    let mut buf = [0u8; 64];
    let mut events = Vec::with_capacity(32);
    loop {
        if shared.shutdown.load(Ordering::SeqCst) || writer_failed.load(Ordering::SeqCst) {
            return;
        }
        match dev.read_timeout(&mut buf, 100) {
            Ok(0) => {}
            Ok(n) => {
                events.clear();
                decoder.feed(&buf[..n], &mut events);
                for ev in events.drain(..) {
                    if tx.send(DeviceMsg::Input(ev)).is_err() {
                        return;
                    }
                }
            }
            Err(e) => {
                log::warn!("read failed: {e}");
                return;
            }
        }
    }
}

enum Job {
    Leds([u8; LED_COUNT]),
    Half(usize, [u8; 256], Box<[u8; 265]>),
}

fn writer_loop(dev: HidDevice, shared: Arc<Shared>, failed: Arc<AtomicBool>) {
    loop {
        let job = {
            let mut o = shared.out.lock();
            loop {
                if o.stop || shared.shutdown.load(Ordering::SeqCst) {
                    return;
                }
                if o.sent_leds != Some(o.leds) {
                    break Job::Leds(o.leds);
                }
                let mut found = None;
                for half in 0..2 {
                    let mut cur = [0u8; 256];
                    cur.copy_from_slice(&o.fb.pages[half * 256..half * 256 + 256]);
                    if o.sent_halves[half] != Some(cur) {
                        found = Some(Job::Half(half, cur, Box::new(protocol::display_report(&o.fb.pages, half))));
                        break;
                    }
                }
                if let Some(j) = found {
                    break j;
                }
                shared.cv.wait_for(&mut o, Duration::from_millis(250));
            }
        };
        // Lock released: blocking write happens here (12-40 ms).
        let (report, done): (Vec<u8>, Box<dyn FnOnce(&mut OutState)>) = match job {
            Job::Leds(l) => (protocol::led_report(&l).to_vec(), Box::new(move |o: &mut OutState| o.sent_leds = Some(l))),
            Job::Half(h, cur, rep) => (rep.to_vec(), Box::new(move |o: &mut OutState| o.sent_halves[h] = Some(cur))),
        };
        assert!(protocol::ALLOWED_OUTPUT_REPORTS.contains(&report[0]), "refusing report 0x{:02X}", report[0]);
        match dev.write(&report) {
            Ok(_) => done(&mut shared.out.lock()),
            Err(e) => {
                log::warn!("write failed: {e}");
                failed.store(true, Ordering::SeqCst);
                return;
            }
        }
    }
}

fn sleep_unless_shutdown(shared: &Shared, d: Duration) {
    let mut o = shared.out.lock();
    if !shared.shutdown.load(Ordering::SeqCst) {
        shared.cv.wait_for(&mut o, d);
    }
}
