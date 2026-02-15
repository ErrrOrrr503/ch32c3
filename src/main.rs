use esp_idf_hal::units::Hertz;
use esp_idf_hal::usb_serial::UsbSerialDriver;
use esp_idf_hal::peripherals::Peripherals;
use esp_idf_hal::usb_serial::config::Config as UsbSerialConfig;
use esp_idf_hal::delay::{FreeRtos, TickType_t};
use esp_idf_hal::gpio::{AnyIOPin, InterruptType, PinDriver, Pull};
use esp_idf_hal::sys::{xTaskGetTickCountFromISR};
use esp_idf_hal::uart::UartDriver;
use esp_idf_hal::uart::config::Config as UartConfig;
use esp_idf_svc::nvs::{EspDefaultNvs, EspDefaultNvsPartition};

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::u32;

use ch32c3::Cmdbuf;

const JITTER_TICKS: u32 = 50;
const PREFIX: &str = "#### CH32C3 ####:";

static G_MODE_CONF: AtomicBool = AtomicBool::new(false);
static G_BTN_LAST_TIMESTAMP: AtomicU32 = AtomicU32::new(0);
static G_BAUDRATE: AtomicU32 = AtomicU32::new(115200);

fn usb_serial_flush(usb_serial: &mut UsbSerialDriver) {
    let mut buf = [0u8, 16];
    while let Ok(n) = usb_serial.read(&mut buf, 0) {
        if n == 0 { break; }
    };
}

fn conf_routine(usb_serial: &mut UsbSerialDriver)  {
    // TODO: TTY crate that just accepts character input/output and provides fancy command addition mechanism.
    let mut cmdbuf = Cmdbuf::<128>::new();
    let mut buf: [u8; _] = [0u8; 1];
    let mut cmd_entered = false;
    loop {
        usb_serial.write(format!("\n\r{PREFIX} Config > ").as_bytes(), TickType_t::MAX).unwrap();
        loop {
            if let Ok(n) = usb_serial.read(&mut buf, 0) {
                if n == 0 { continue; }
                if buf[0] == '\t' as u8 {
                    // NIY, TAB-complete.
                    continue;
                }
                if buf[0] == 0x08 as u8 {
                    // NIY, backspace support.
                    continue;
                }
                if buf[0] == '\r' as u8 {
                    usb_serial.write(format!("\n\r").as_bytes(), TickType_t::MAX).unwrap();
                } else {
                    usb_serial.write(&buf, TickType_t::MAX).unwrap();
                }

                if let Err(_) = cmdbuf.append(buf[0]) {
                    usb_serial.write(format!("\n\rError : Too long command!\n\r").as_bytes(), TickType_t::MAX).unwrap();
                    cmdbuf.reset();
                    usb_serial_flush(usb_serial);
                    break;
                }
                if let Ok(cmd_end) = cmdbuf.get_slice(-1, -1) {
                    if cmd_end[0] == '\r' as u8 {
                        cmd_entered = true;
                    }
                }
            }
            if cmd_entered {
                // TODO: self written iterator is ok, but .split is better, anyway from_utf8 is used...
                let mut argvs = cmdbuf.iter_tokens(|c: u8| {c == ' ' as u8 || c == '\r' as u8});
                if let Some(argv0) = argvs.next() {
                    match core::str::from_utf8(argv0) {
                        Ok("help") => {
                            usb_serial.write(format!("help:\t\tdisplay this.\n\r").as_bytes(), TickType_t::MAX).unwrap();
                            usb_serial.write(format!("baud <rate>:\tset device baudrate.\n\r").as_bytes(), TickType_t::MAX).unwrap();
                            usb_serial.write(format!("exit:\t\texit config cli.\n\r").as_bytes(), TickType_t::MAX).unwrap();
                        }
                        Ok("baud") => {
                            let mut baud: u32 = 0;
                            if let Some(argv1) = argvs.next() {
                                if let Ok(baud_str) = core::str::from_utf8(argv1) {
                                    if let Ok(val) =  baud_str.parse() {
                                        baud = val;
                                    }
                                }
                            }
                            if baud > 0 {
                                G_BAUDRATE.store(baud, Ordering::Relaxed);
                            } else {
                                usb_serial.write(format!("Error : can't parse baudrate value.\n\r").as_bytes(), TickType_t::MAX).unwrap();
                            }
                        }
                        Ok("exit") => {
                            G_MODE_CONF.store(false, Ordering::Release);
                            usb_serial.write(format!("Exiting config...\n\r").as_bytes(), TickType_t::MAX).unwrap();
                            return
                        }
                        Ok(command) => {
                            usb_serial.write(format!("Error : Unknown command \'{command}\', use help.\n\r").as_bytes(), TickType_t::MAX).unwrap();
                        }
                        _ => {
                            usb_serial.write(format!("Error : Failed to parse cmdline.\n\r").as_bytes(), TickType_t::MAX).unwrap();
                        }
                    }
                }
                cmdbuf.reset();
                cmd_entered = false;
                break;
            }
        }
    }
}

fn copy_routine(usb_serial: &mut UsbSerialDriver, uart_serial: &mut UartDriver) {
    let mut buf = [0u8; 64];
    if let Ok(n) = usb_serial.read(&mut buf, 0) {
        if n > 0 {
            let _ = uart_serial.write(&buf[..n]);
        }
    }
    if let Ok(n) = uart_serial.read(&mut buf, 0) {
        if n > 0 {
            let _ = usb_serial.write(&buf[..n], 0);
        }
    }
}

fn main() {
    // It is necessary to call this function once. Otherwise, some patches to the runtime
    // implemented by esp-idf-sys might not link properly. See https://github.com/esp-rs/esp-idf-template/issues/71
    esp_idf_svc::sys::link_patches();

    let p = Peripherals::take().unwrap();

    let mut btn = PinDriver::input(p.pins.gpio9).unwrap();
    btn.set_pull(Pull::Up).unwrap();
    btn.set_interrupt_type(InterruptType::NegEdge).unwrap();
    unsafe {
        btn.subscribe(|| {
            let last_timestamp = G_BTN_LAST_TIMESTAMP.load(Ordering::Relaxed);
            let curr_timestamp = xTaskGetTickCountFromISR() as u32;

            if curr_timestamp - last_timestamp > JITTER_TICKS {
                G_MODE_CONF.store(true, Ordering::Relaxed);
                G_BTN_LAST_TIMESTAMP.store(curr_timestamp, Ordering::Relaxed);
            }
        }).unwrap();
    }
    btn.enable_interrupt().unwrap();
    let mut last_btn_int: u32 = 0;

    let usb_config = UsbSerialConfig::default().rx_buffer_size(1024).tx_buffer_size(1024);
    let mut usb_serial = UsbSerialDriver::new(
        p.usb_serial,
        p.pins.gpio18, // D-
        p.pins.gpio19, // D+
        &usb_config,
    ).unwrap();

    let nvs_part = EspDefaultNvsPartition::take().unwrap();
    let nvs = EspDefaultNvs::new(nvs_part, "ch32c3", true).unwrap();
    let mut baudrate = G_BAUDRATE.load(Ordering::Relaxed);
    let stored_baudrate = nvs.get_u32("baudrate").unwrap_or(Some(0u32)).unwrap_or(0u32);
    if stored_baudrate != 0 {
        baudrate = stored_baudrate;
        G_BAUDRATE.store(baudrate, Ordering::Relaxed);
    } else {
        nvs.set_u32("baudrate", baudrate).unwrap();
    }

    let uart_config = UartConfig::default().baudrate(Hertz(baudrate)).queue_size(1024);
    let mut uart_serial = UartDriver::new(
        p.uart0,
        p.pins.gpio20,
        p.pins.gpio21,
        Option::<AnyIOPin>::None,
        Option::<AnyIOPin>::None,
        &uart_config,
    ).unwrap();

    while !usb_serial.is_connected() {
        FreeRtos::delay_ms(100);
    }
    usb_serial.write(format!("\n\r").as_bytes(), TickType_t::MAX).unwrap();
    FreeRtos::delay_ms(200);
    usb_serial.write(format!("\n\r{PREFIX} Connected! Baud rate is {baudrate}. Press BOOT button to enter config menu.\r\n").as_bytes(), TickType_t::MAX).unwrap();

    loop {
        if G_MODE_CONF.load(Ordering::Acquire) == true {
            conf_routine(&mut usb_serial);
        } else {
            copy_routine(&mut usb_serial, &mut uart_serial);
        }

        let new_baud = G_BAUDRATE.load(Ordering::Relaxed);
        if new_baud != baudrate {
            baudrate = new_baud;
            nvs.set_u32("baudrate", baudrate).unwrap();
            uart_serial.change_baudrate(baudrate).unwrap();
            usb_serial.write(format!("{PREFIX} Baud rate changed to {baudrate}.\r\n").as_bytes(), u32::MAX).unwrap();
        }

        let curr_last_btn_int = G_BTN_LAST_TIMESTAMP.load(Ordering::Relaxed);
        if last_btn_int != curr_last_btn_int {
            btn.enable_interrupt().unwrap();
            last_btn_int = curr_last_btn_int;
        }
        // if not disabling watchdog for idle task in sdkconfig, out task will have to yield via delay.
        //FreeRtos::delay_ms(1);
    }
}
