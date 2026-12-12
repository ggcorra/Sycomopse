//! Protocollo hardware USB/HID per periferiche Razer.
//! Report a 90 byte conforme allo standard OpenRazer, preceduto dal Report ID 0x00.

pub const RAZER_VENDOR_ID: u16 = 0x1532;
pub const RAZER_VIPER_V3_HYPERSPEED_PID: u16 = 0x00B8;

pub const CMD_CLASS_SYSTEM: u8 = 0x00;
pub const CMD_CLASS_DPI: u8 = 0x04;
pub const CMD_CLASS_POWER: u8 = 0x07;

pub const CMD_ID_GET_BATTERY: u8 = 0x80;
pub const CMD_ID_GET_CHARGING: u8 = 0x84;
pub const CMD_ID_GET_DPI: u8 = 0x85;
pub const CMD_ID_SET_DPI: u8 = 0x05;
pub const CMD_ID_GET_POLLING_RATE: u8 = 0x85;
pub const CMD_ID_SET_POLLING_RATE: u8 = 0x05;

pub const STATUS_BUSY: u8 = 0x01;
pub const STATUS_SUCCESS: u8 = 0x02;

#[derive(Clone, Copy, Debug)]
pub struct BatteryStatus {
    pub level: u8,
    pub raw: u8,
    pub charging: bool,
}

pub const REPORT_LEN: usize = 91;

/// Il Viper V3 HyperSpeed accetta solo 125, 500 e 1000 Hz.
/// 250 Hz non è supportato dal protocollo classico del ricevitore.
pub fn polling_rate_to_byte(rate: u32) -> Option<u8> {
    match rate {
        1000 => Some(0x01),
        500 => Some(0x02),
        125 => Some(0x08),
        _ => None,
    }
}

pub fn byte_to_polling_rate(byte: u8) -> Option<u32> {
    match byte {
        0x01 => Some(1000),
        0x02 => Some(500),
        0x08 => Some(125),
        _ => None,
    }
}

/// XOR dei byte 2..88 (checksum hardware Razer).
pub fn calculate_crc(report: &[u8]) -> u8 {
    report[2..88].iter().fold(0u8, |crc, b| crc ^ b)
}

/// Costruisce il payload di 91 byte (Report ID 0x00 + report di 90 byte).
pub fn build_razer_report(cmd_class: u8, cmd_id: u8, data_size: u8, args: &[u8]) -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    // report[0] = Report ID 0x00
    let body = &mut report[1..];
    body[0] = 0x00; // Status iniziale
    body[1] = 0x1F; // Transaction ID
    body[2] = 0x00; // Remaining packets
    body[3] = 0x00;
    body[4] = 0x00; // Protocol type
    body[5] = data_size;
    body[6] = cmd_class;
    body[7] = cmd_id;

    let length = args.len().min(80);
    body[8..8 + length].copy_from_slice(&args[..length]);

    body[88] = calculate_crc(body);
    body[89] = 0x00;
    report
}

fn status_ok(response: &[u8]) -> bool {
    response.len() >= REPORT_LEN && response[1] == STATUS_SUCCESS
}

/// Risposta batteria: (percentuale 0-100, valore raw 0-255).
pub fn parse_battery_response(response: &[u8]) -> Option<(u8, u8)> {
    if !status_ok(response) {
        return None;
    }
    let raw = response[10];
    let percentage = ((raw as f32 / 255.0) * 100.0).round() as i32;
    Some((percentage.clamp(0, 100) as u8, raw))
}

pub fn parse_charging_response(response: &[u8]) -> Option<bool> {
    if !status_ok(response) {
        return None;
    }
    Some(response[10] == 1)
}

pub fn parse_dpi_response(response: &[u8]) -> Option<(u16, u16)> {
    if !status_ok(response) {
        return None;
    }
    let x = ((response[10] as u16) << 8) | response[11] as u16;
    let y = ((response[12] as u16) << 8) | response[13] as u16;
    Some((x, y))
}

pub fn parse_polling_rate_response(response: &[u8]) -> Option<u32> {
    if !status_ok(response) {
        return None;
    }
    byte_to_polling_rate(response[9])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_covers_bytes_2_to_87() {
        let mut report = [0u8; 90];
        report[2] = 0xAA;
        report[87] = 0x0F;
        report[1] = 0xFF;
        report[88] = 0x55;
        assert_eq!(calculate_crc(&report), 0xA5);
    }

    #[test]
    fn builds_ninety_one_byte_report_with_valid_crc() {
        let report = build_razer_report(CMD_CLASS_DPI, CMD_ID_SET_DPI, 5, &[0, 0x03, 0x20, 0x03, 0x20]);
        assert_eq!(report.len(), 91);
        assert_eq!(report[0], 0x00);
        assert_eq!(report[1], 0x00);
        assert_eq!(report[2], 0x1F);
        assert_eq!(report[6], 5);
        assert_eq!(report[7], CMD_CLASS_DPI);
        assert_eq!(report[8], CMD_ID_SET_DPI);
        assert_eq!(report[9], 0x00);
        assert_eq!(report[10], 0x03);
        assert_eq!(report[89], calculate_crc(&report[1..]));
        assert_eq!(report[90], 0x00);
    }

    #[test]
    fn parses_battery_and_polling_responses() {
        let mut battery = [0u8; 91];
        battery[1] = STATUS_SUCCESS;
        battery[10] = 255;
        assert_eq!(parse_battery_response(&battery), Some((100, 255)));

        let mut polling = [0u8; 91];
        polling[1] = STATUS_SUCCESS;
        polling[9] = 0x08;
        assert_eq!(parse_polling_rate_response(&polling), Some(125));
    }

    #[test]
    fn polling_rates_match_the_device() {
        assert_eq!(polling_rate_to_byte(125), Some(0x08));
        assert_eq!(polling_rate_to_byte(500), Some(0x02));
        assert_eq!(polling_rate_to_byte(1000), Some(0x01));
        assert_eq!(polling_rate_to_byte(250), None);
        assert_eq!(byte_to_polling_rate(0x04), None);
    }
}
