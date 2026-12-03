//! Wi-Fi provider: signal from /proc/net/wireless, network name and speed from NetworkManager (system bus).

use std::collections::HashMap;

use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::Provider;

/// (interface, link quality 0..100) of the first wireless interface; /proc gives quality out of 70.
pub fn parse_wireless(text: &str) -> Option<(String, f64)> {
    let line = text.lines().nth(2)?;
    let (iface, rest) = line.split_once(':')?;
    let quality: f64 = rest
        .split_whitespace()
        .nth(1)?
        .trim_end_matches('.')
        .parse()
        .ok()?;
    Some((
        iface.trim().to_string(),
        (quality / 70.0 * 100.0).clamp(0.0, 100.0).round(),
    ))
}

#[derive(Default)]
pub struct Wifi {
    conn: Option<zbus::blocking::Connection>,
}

type Props = HashMap<String, OwnedValue>;

pub struct Active {
    ssid: String,
    rate: Option<f64>,
    strength: Option<f64>,
}

impl Wifi {
    fn get_all(&self, path: &str, iface: &str) -> zbus::Result<Props> {
        let c = self.conn.as_ref().expect("connected");
        c.call_method(
            Some("org.freedesktop.NetworkManager"),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "GetAll",
            &(iface,),
        )?
        .body()
        .deserialize()
    }

    /// (name of the active Wi-Fi network, bitrate Mb/s, access point strength %) from NetworkManager.
    fn active(&mut self) -> zbus::Result<Option<Active>> {
        if self.conn.is_none() {
            self.conn = Some(zbus::blocking::Connection::system()?);
        }
        let nm = self.get_all(
            "/org/freedesktop/NetworkManager",
            "org.freedesktop.NetworkManager",
        )?;
        let Some(conns) = nm
            .get("ActiveConnections")
            .and_then(|v| Vec::<OwnedObjectPath>::try_from(v.try_clone().ok()?).ok())
        else {
            return Ok(None);
        };
        for c in conns {
            let a = self.get_all(
                c.as_str(),
                "org.freedesktop.NetworkManager.Connection.Active",
            )?;
            let kind = a
                .get("Type")
                .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
                .unwrap_or_default();
            if kind != "802-11-wireless" {
                continue;
            }
            let id = a
                .get("Id")
                .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
                .unwrap_or_default();
            let devs = a
                .get("Devices")
                .and_then(|v| Vec::<OwnedObjectPath>::try_from(v.try_clone().ok()?).ok())
                .unwrap_or_default();
            let dev = devs.first().and_then(|d| {
                self.get_all(d.as_str(), "org.freedesktop.NetworkManager.Device.Wireless")
                    .ok()
            });
            let rate = dev.as_ref().and_then(|w| {
                u32::try_from(w.get("Bitrate")?.try_clone().ok()?)
                    .ok()
                    .map(|kbps| kbps as f64 / 1000.0)
            });
            let ap = dev.as_ref().and_then(|w| {
                OwnedObjectPath::try_from(w.get("ActiveAccessPoint")?.try_clone().ok()?).ok()
            });
            let strength = ap
                .and_then(|p| {
                    self.get_all(p.as_str(), "org.freedesktop.NetworkManager.AccessPoint")
                        .ok()
                })
                .and_then(|a| u8::try_from(a.get("Strength")?.try_clone().ok()?).ok())
                .map(f64::from);
            return Ok(Some(Active {
                ssid: id,
                rate,
                strength,
            }));
        }
        Ok(None)
    }
}

impl Provider for Wifi {
    fn id(&self) -> &'static str {
        "wifi"
    }

    fn sample(&mut self) -> Option<serde_json::Value> {
        let wireless = std::fs::read_to_string("/proc/net/wireless")
            .ok()
            .and_then(|t| parse_wireless(&t));
        let active = self.active().unwrap_or_else(|_| {
            self.conn = None;
            None
        });
        let (iface, quality) = wireless.map_or((String::new(), None), |(i, q)| (i, Some(q)));
        let (ssid, rate, strength) = active.map_or((String::new(), None, None), |a| {
            (a.ssid, a.rate, a.strength)
        });
        let signal = quality.or(strength);
        Some(serde_json::json!({
            "connected": !ssid.is_empty() || signal.is_some(),
            "ssid": ssid, "iface": iface, "signal_percent": signal, "rate_mbps": rate,
        }))
    }

    fn reset(&mut self) {
        self.conn = None;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wireless_line() {
        let t = "Inter-| sta-|   Quality\n face | tus | link level noise\nwlp2s0: 0000   56.  -54.  -256        0      0      0      0     12        0\n";
        assert_eq!(super::parse_wireless(t), Some(("wlp2s0".to_string(), 80.0)));
        assert_eq!(super::parse_wireless("only\nheaders\n"), None);
    }
}
