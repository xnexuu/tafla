use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

use if_addrs::{IfAddr, IfOperStatus};

const PROBE: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);
const VIRTUAL: [&str; 22] = [
    "vethernet",
    "wsl",
    "hyper-v",
    "docker",
    "podman",
    "virtualbox",
    "vboxnet",
    "vmware",
    "vmnet",
    "virbr",
    "vpn",
    "wireguard",
    "nordlynx",
    "tailscale",
    "zerotier",
    "hamachi",
    "radmin",
    "utun",
    "warp",
    "npcap",
    "loopback",
    "bluetooth",
];
const VIRTUAL_START: [&str; 6] = ["br-", "veth", "tap", "tun", "wg", "ppp"];
const HOME_START: [&str; 6] = ["wi-fi", "wifi", "wl", "ethernet", "en", "eth"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneNetwork {
    pub name: String,
    pub address: Ipv4Addr,
}

#[derive(Clone, Debug)]
struct Found {
    network: PhoneNetwork,
    direct: bool,
    routed: bool,
}

impl Found {
    fn score(&self) -> i32 {
        let name = self.network.name.to_lowercase();
        let address = self.network.address;
        let starts = |list: &[&str]| list.iter().any(|start| name.starts_with(start));
        let made = VIRTUAL.iter().any(|part| name.contains(part)) || starts(&VIRTUAL_START);
        let mut score = match address.octets() {
            [192, 168, ..] => 20,
            [10, ..] => 10,
            [169, 254, ..] => -50,
            _ => 0,
        };
        if made {
            score -= 100;
        } else if starts(&HOME_START) {
            score += 10;
        }
        if self.direct {
            score -= 50;
        }
        if self.routed {
            score += 5;
        }
        score
    }
}

pub(super) fn is_near(address: Ipv4Addr) -> bool {
    address.is_private() || address.is_link_local() || address.is_loopback()
}

pub(super) fn find() -> Vec<PhoneNetwork> {
    let interfaces = match if_addrs::get_if_addrs() {
        Ok(interfaces) => interfaces,
        Err(error) => {
            log::warn!("phone: cannot list the networks: {error}");
            return Vec::new();
        }
    };
    let routed = routed();
    let found = interfaces.into_iter().filter_map(|interface| {
        let IfAddr::V4(address) = &interface.addr else {
            return None;
        };
        let up = matches!(
            interface.oper_status,
            IfOperStatus::Up | IfOperStatus::Unknown
        );
        let address = address.ip;
        (up && is_near(address) && !address.is_loopback()).then(|| Found {
            network: PhoneNetwork {
                name: interface.name.clone(),
                address,
            },
            direct: interface.is_p2p,
            routed: routed == Some(address),
        })
    });
    ranked(found.collect())
}

fn ranked(mut found: Vec<Found>) -> Vec<PhoneNetwork> {
    found.sort_by_key(|found| std::cmp::Reverse(found.score()));
    let mut networks: Vec<PhoneNetwork> = Vec::new();
    for Found { network, .. } in found {
        if networks.iter().all(|kept| kept.address != network.address) {
            networks.push(network);
        }
    }
    networks
}

pub(super) fn choose<'a>(
    networks: &'a [PhoneNetwork],
    wanted: Option<&str>,
    current: Option<Ipv4Addr>,
) -> Option<&'a PhoneNetwork> {
    let named = wanted.and_then(|name| networks.iter().find(|network| network.name == name));
    named
        .or_else(|| {
            networks
                .iter()
                .find(|network| Some(network.address) == current)
        })
        .or_else(|| networks.first())
}

fn routed() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(PROBE).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(address) if IpAddr::V4(*address.ip()).is_unspecified() => None,
        SocketAddr::V4(address) => Some(*address.ip()),
        SocketAddr::V6(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, address: [u8; 4]) -> Found {
        Found {
            network: PhoneNetwork {
                name: name.to_owned(),
                address: address.into(),
            },
            direct: false,
            routed: false,
        }
    }

    fn first(found: &[Found]) -> String {
        ranked(found.to_vec())[0].name.clone()
    }

    #[test]
    fn the_home_network_comes_before_virtual_ones() {
        let wsl = found("vEthernet (WSL (Hyper-V firewall))", [172, 28, 80, 1]);
        let docker = found("docker0", [172, 17, 0, 1]);
        let vbox = found("VirtualBox Host-Only Network", [192, 168, 56, 1]);
        let wifi = found("Wi-Fi", [192, 168, 1, 20]);
        assert_eq!(first(&[wsl.clone(), docker, vbox, wifi]), "Wi-Fi");

        let vpn = Found {
            routed: true,
            ..found("Work", [10, 8, 0, 2])
        };
        let tunnel = Found {
            direct: true,
            routed: true,
            ..found("Office", [192, 168, 90, 2])
        };
        let cable = found("Ethernet 2", [10, 0, 0, 5]);
        assert_eq!(first(&[vpn, tunnel, cable]), "Ethernet 2");

        let bridged = Found {
            routed: true,
            ..found("vEthernet (External)", [192, 168, 1, 20])
        };
        assert_eq!(first(&[wsl, bridged]), "vEthernet (External)");
    }

    #[test]
    fn a_picked_network_wins_and_the_one_in_use_stays() {
        let networks = ranked(vec![
            found("Wi-Fi", [192, 168, 1, 20]),
            found("Ethernet", [192, 168, 2, 20]),
            found("Work", [10, 8, 0, 2]),
        ]);
        let chosen = |wanted, current: Option<[u8; 4]>| {
            choose(&networks, wanted, current.map(Ipv4Addr::from)).map(|one| one.name.as_str())
        };

        assert_eq!(chosen(None, None), Some("Wi-Fi"));
        assert_eq!(chosen(Some("Work"), Some([192, 168, 2, 20])), Some("Work"));
        assert_eq!(chosen(Some("Gone"), None), Some("Wi-Fi"));
        assert_eq!(chosen(None, Some([192, 168, 2, 20])), Some("Ethernet"));
        assert_eq!(chosen(None, Some([192, 168, 3, 20])), Some("Wi-Fi"));
        assert_eq!(choose(&[], Some("Wi-Fi"), None), None);
    }

    #[test]
    fn only_addresses_from_the_same_network_are_near() {
        for near in [
            [10, 0, 0, 1],
            [172, 16, 0, 1],
            [192, 168, 1, 1],
            [169, 254, 1, 1],
            [127, 0, 0, 1],
        ] {
            assert!(is_near(near.into()), "{near:?}");
        }
        for far in [
            [8, 8, 8, 8],
            [172, 32, 0, 1],
            [100, 64, 0, 1],
            [192, 169, 0, 1],
            [0, 0, 0, 0],
        ] {
            assert!(!is_near(far.into()), "{far:?}");
        }
    }
}
