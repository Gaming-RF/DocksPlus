//! Devices provider: accessory batteries (mouse, keyboard, headset…) from UPower on the system bus; empty without UPower.

use std::collections::HashMap;

use serde::Serialize;
use zbus::zvariant::OwnedValue;

use crate::{round1, Provider};

/// Matches `type.DeviceBattery` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceBattery {
    pub name: String,
    pub kind: String,
    pub percent: f64,
    pub charging: bool,
}

/// UPower device Type -> our kind; None for the machine's own power (line power, system battery, UPS).
pub fn kind(upower_type: u32) -> Option<&'static str> {
    Some(match upower_type {
        0..=4 | 11 => return None,
        5 => "mouse",
        6 => "keyboard",
        8 => "phone",
        10 => "tablet",
        12 => "gamepad",
        13 => "pen",
        17 => "headset",
        18 => "speaker",
        19 => "headphones",
        _ => "other",
    })
}

type Props = HashMap<String, OwnedValue>;

fn prop<T: TryFrom<OwnedValue>>(p: &Props, k: &str) -> Option<T> {
    p.get(k)
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| T::try_from(v).ok())
}

/// Pure: one UPower device's properties -> a battery to show (accessories that report a level only).
pub fn parse(p: &Props) -> Option<DeviceBattery> {
    if prop::<bool>(p, "PowerSupply") == Some(true) || prop::<bool>(p, "IsPresent") == Some(false) {
        return None;
    }
    let kind = kind(prop::<u32>(p, "Type")?)?;
    let percent: f64 = prop(p, "Percentage")?;
    let model: String = prop(p, "Model").unwrap_or_default();
    Some(DeviceBattery {
        name: if model.trim().is_empty() {
            kind.to_string()
        } else {
            model.trim().to_string()
        },
        kind: kind.into(),
        percent: round1(percent),
        charging: matches!(prop::<u32>(p, "State"), Some(1 | 5)),
    })
}

#[derive(Default)]
pub struct Devices {
    conn: Option<zbus::blocking::Connection>,
}

impl Devices {
    fn read(&mut self) -> zbus::Result<Vec<DeviceBattery>> {
        if self.conn.is_none() {
            self.conn = Some(zbus::blocking::Connection::system()?);
        }
        let conn = self.conn.as_ref().expect("just set");
        let paths: Vec<zbus::zvariant::OwnedObjectPath> = conn
            .call_method(
                Some("org.freedesktop.UPower"),
                "/org/freedesktop/UPower",
                Some("org.freedesktop.UPower"),
                "EnumerateDevices",
                &(),
            )?
            .body()
            .deserialize()?;
        let mut out = vec![];
        for path in paths {
            let props: Props = conn
                .call_method(
                    Some("org.freedesktop.UPower"),
                    path.as_str(),
                    Some("org.freedesktop.DBus.Properties"),
                    "GetAll",
                    &("org.freedesktop.UPower.Device",),
                )?
                .body()
                .deserialize()?;
            out.extend(parse(&props));
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }
}

impl Provider for Devices {
    fn id(&self) -> &'static str {
        "devices"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let devices = self.read().unwrap_or_else(|_| {
            self.conn = None; // no system bus or no UPower: show none, try again next time
            vec![]
        });
        Some(serde_json::json!({ "devices": devices }))
    }

    fn reset(&mut self) {
        self.conn = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{OwnedValue, Str, Value};

    fn props(t: u32, model: &str, pct: f64, power_supply: bool) -> Props {
        let mut p = Props::new();
        p.insert("Type".into(), OwnedValue::from(t));
        p.insert(
            "Model".into(),
            Value::from(Str::from(model.to_string()))
                .try_into()
                .unwrap(),
        );
        p.insert("Percentage".into(), OwnedValue::from(pct));
        p.insert("PowerSupply".into(), OwnedValue::from(power_supply));
        p.insert("State".into(), OwnedValue::from(1u32));
        p
    }

    #[test]
    fn accessories_only() {
        let buds = parse(&props(17, " Buds ", 81.0, false)).unwrap();
        assert_eq!(
            (buds.name.as_str(), buds.kind.as_str(), buds.charging),
            ("Buds", "headset", true)
        );
        assert!(
            parse(&props(2, "BAT0", 50.0, true)).is_none(),
            "system battery"
        );
        assert!(parse(&props(1, "AC", 0.0, true)).is_none(), "line power");
        assert_eq!(parse(&props(5, "", 40.0, false)).unwrap().name, "mouse");
    }
}
