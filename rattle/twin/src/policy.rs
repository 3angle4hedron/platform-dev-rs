//! Pure-Rust twin of the platform-dev device-selection core
//! (`../core/src/agent_policy.rt`).
//!
//! Calls the crate's own `parse_devices`, `device_score` and `pick_device`, so the Rattle
//! core is held to the exact functions the CLI ships. Same decisions, same selftest names.

use platform_dev::android::{parse_devices, Device};
use platform_dev::phone::{device_score, pick_device};

/// Score a device record; `None` fields are absent model/product/device.
pub fn score(serial: &str, state: &str, model: Option<&str>, product: Option<&str>, device: Option<&str>) -> i32 {
    let d = Device {
        serial: serial.to_string(),
        state: state.to_string(),
        model: model.map(str::to_string),
        product: product.map(str::to_string),
        device: device.map(str::to_string),
        transport_id: None,
    };
    device_score(&d)
}

/// Parse `adb devices -l` text and pick the requested serial or the best usable phone.
pub fn pick(text: &str, serial: Option<&str>) -> Option<String> {
    let devices = parse_devices(text);
    pick_device(&devices, serial).map(|d| d.serial)
}

fn dev(serial: &str, state: &str, model: Option<&str>) -> Device {
    Device {
        serial: serial.to_string(),
        state: state.to_string(),
        model: model.map(str::to_string),
        product: None,
        device: None,
        transport_id: None,
    }
}

/// In-binary selftest: same names and results as the Rattle core.
pub fn selftest() -> Vec<(&'static str, bool)> {
    let mut v: Vec<(&'static str, bool)> = Vec::new();

    let text = "List of devices attached\n* daemon started successfully\n340YC20G9L0FH5 device product:eureka model:Quest_3S device:eureka transport_id:1\n192.0.2.10:5555 device product:dm3q model:SM_S938W device:dm3q transport_id:2\nR5CY425BGGX device product:dm3q model:SM_S938W device:dm3q transport_id:3\nemulator-5554 device product:sdk_gphone64_x86_64 model:sdk_gphone64_x86_64 device:emu64xa transport_id:4\nR58M12345AB unauthorized transport_id:5\n";
    let devices = parse_devices(text);
    v.push(("parse skips header and star lines", devices.len() == 5));
    v.push(("parse reads serial and state", devices[0].serial == "340YC20G9L0FH5" && devices[0].state == "device"));
    v.push((
        "parse reads model product device",
        devices[1].model.as_deref() == Some("SM_S938W") && devices[1].transport_id.as_deref() == Some("2"),
    ));
    v.push(("parse keeps unauthorized", devices[4].state == "unauthorized" && devices[4].model.is_none()));
    v.push(("parse ignores short lines", parse_devices("stray\n").is_empty()));
    v.push(("score plain phone is zero", device_score(&dev("R5CY", "device", Some("SM_S938W"))) == 0));
    v.push(("score headset is minus two", device_score(&dev("340YC", "device", Some("Quest_3S"))) == -2));
    v.push(("score wireless is minus five", device_score(&dev("192.0.2.10:5555", "device", None)) == -5));
    v.push(("score emulator is minus ten", device_score(&dev("emulator-5554", "device", None)) == -10));
    v.push(("score unauthorized is minus hundred", device_score(&dev("R58M", "unauthorized", None)) == -100));
    v.push(("score vr label folds", device_score(&dev("X1", "device", Some("MY_VR_HEAD"))) == -2));
    let picked = pick_device(&devices, None);
    v.push((
        "pick prefers phone over headset and wireless",
        picked.as_ref().map(|d| d.serial.as_str()) == Some("R5CY425BGGX"),
    ));
    v.push((
        "pick honours explicit serial",
        pick_device(&devices, Some("340YC20G9L0FH5")).map(|d| d.serial) == Some(String::from("340YC20G9L0FH5")),
    ));
    v.push((
        "pick explicit serial ignores state",
        pick_device(&devices, Some("R58M12345AB")).map(|d| d.serial) == Some(String::from("R58M12345AB")),
    ));
    v.push(("pick missing serial is none", pick_device(&devices, Some("missing")).is_none()));
    v.push((
        "pick empty serial falls back to best",
        pick_device(&devices, Some("")).map(|d| d.serial) == Some(String::from("R5CY425BGGX")),
    ));
    v.push(("pick no usable device is none", pick_device(&parse_devices("R58M unauthorized\n"), None).is_none()));
    let tie = parse_devices("A1 device\nB2 device\n");
    v.push(("pick tie takes the last", pick_device(&tie, None).map(|d| d.serial) == Some(String::from("B2"))));
    v.push(("pick empty list is none", pick_device(&Vec::new(), None).is_none()));

    v
}
