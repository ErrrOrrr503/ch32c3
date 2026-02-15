# CH32C3

Convert ESP32-C3 to 3v3 USB-UART Bridge i.e. for routers debugging.

## Build

1. Clone the repository:
   ```bash
   git clone https://github.com/errrorrr503/ch32c3
   cd ch32c3
   ```

2. Install dependencies:
   ```bash
   # install rustup from your repo
   cargo install cargo-generate
   cargo install ldproxy
   cargo install espup
   cargo install espflash
   ```
   See more at [esp-idf-template prerequisites](https://github.com/esp-rs/esp-idf-template?tab=readme-ov-file#prerequisites).

3. Connect esp32c3 and run cargo to build and flash:
   ```bash
   cargo run --release
   ```

## Usage

1. Connect ESP32-C3's pins 20 and 21 to UART (do not forget to connect GND).
2. Connect ESP32-C3 to PC, `/dev/ttyACM0` shall appear.
3. Run minicom (baudrate is not applicable to esp32-c3's usb-cdc):
   ```bash
   minicom -D /dev/ttyACM0
   ```
4. Default UART baudrate is 115200. If you need, to change it, press BOOT (gpio 9) button to enter config shell.
5. Set needed baudrate. It will be applied on config shell exit and stored in eeprom (non-volatile storage):
   ```bash
   #### CH32C3 ####: Config > baud 115200

   #### CH32C3 ####: Config > exit
   Exiting config...
   ```

## Todo
- Implement/find proper cli with backspace, tab completion, etc.