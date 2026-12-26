use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Mutex, PoisonError};

use anyhow::{Context as _, Result};
use if_addrs::{IfAddr, IfOperStatus};
use serde::{Deserialize, Serialize};

const SWITCH: &str = "vethernet";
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
    pub(super) home: bool,
    pub(super) rank: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pick {
    name: String,
    address: Ipv4Addr,
}

impl Pick {
    pub(super) fn of(network: &PhoneNetwork) -> Self {
        Self {
            name: network.name.clone(),
            address: network.address,
        }
    }
}

#[derive(Clone, Debug)]
struct Found {
    name: String,
    address: Ipv4Addr,
    direct: bool,
    routed: bool,
    bridged: bool,
}

impl Found {
    fn network(self) -> PhoneNetwork {
        let name = self.name.to_lowercase();
        let address = self.address;
        let starts = |list: &[&str]| list.iter().any(|start| name.starts_with(start));
        let made = !self.bridged
            && (VIRTUAL.iter().any(|part| name.contains(part)) || starts(&VIRTUAL_START));
        let mut rank = match address.octets() {
            [192, 168, ..] => 20,
            [10, ..] => 10,
            [169, 254, ..] => -50,
            _ => 0,
        };
        if made {
            rank -= 100;
        } else if starts(&HOME_START) {
            rank += 10;
        }
        if self.direct {
            rank -= 50;
        }
        PhoneNetwork {
            home: !made && !self.direct && !address.is_link_local(),
            name: self.name,
            address,
            rank,
        }
    }
}

#[derive(Default)]
pub(super) struct Bridges(Mutex<HashSet<(String, Ipv4Addr)>>);

impl Bridges {
    fn mark(&self, found: &mut [Found]) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for found in found {
            if !found.name.to_lowercase().starts_with(SWITCH) {
                continue;
            }
            let place = (found.name.clone(), found.address);
            found.bridged = found.routed || known.contains(&place);
            if found.bridged {
                known.insert(place);
            }
        }
    }
}

pub(super) fn is_near(address: Ipv4Addr) -> bool {
    address.is_private() || address.is_link_local() || address.is_loopback()
}

pub(super) fn find(bridges: &Bridges) -> Result<Vec<PhoneNetwork>> {
    let interfaces = if_addrs::get_if_addrs().context("cannot list the networks")?;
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
            name: interface.name.clone(),
            address,
            direct: interface.is_p2p,
            routed: routed == Some(address),
            bridged: false,
        })
    });
    let mut found: Vec<Found> = found.collect();
    bridges.mark(&mut found);
    Ok(ranked(found))
}

fn ranked(mut found: Vec<Found>) -> Vec<PhoneNetwork> {
    found.sort_by_key(|found| std::cmp::Reverse(found.routed));
    let mut found: Vec<PhoneNetwork> = found.into_iter().map(Found::network).collect();
    found.sort_by_key(|network| std::cmp::Reverse((network.home, network.rank)));
    let mut networks: Vec<PhoneNetwork> = Vec::new();
    for network in found {
        if networks.iter().all(|kept| kept.address != network.address) {
            networks.push(network);
        }
    }
    networks
}

pub(super) fn choose<'a>(
    networks: &'a [PhoneNetwork],
    picked: Option<&Pick>,
    current: Option<Ipv4Addr>,
) -> Option<&'a PhoneNetwork> {
    let named = |network: &&PhoneNetwork| picked.is_some_and(|pick| network.name == pick.name);
    let exact = networks
        .iter()
        .filter(named)
        .find(|network| picked.is_some_and(|pick| network.address == pick.address));
    if let Some(network) = exact.or_else(|| networks.iter().find(named)) {
        return Some(network);
    }
    let best = networks.iter().find(|network| network.home)?;
    let kept = networks.iter().find(|network| {
        network.home && network.rank >= best.rank && Some(network.address) == current
    });
    Some(kept.unwrap_or(best))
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
            name: name.to_owned(),
            address: address.into(),
            direct: false,
            routed: false,
            bridged: false,
        }
    }

    fn first(found: &[Found]) -> String {
        let mut found = found.to_vec();
        Bridges::default().mark(&mut found);
        ranked(found)[0].name.clone()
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
    fn the_pick_wins_down_to_its_address() {
        let networks = ranked(vec![
            found("Wi-Fi", [192, 168, 1, 20]),
            found("Ethernet", [192, 168, 2, 20]),
            found("Ethernet", [192, 168, 2, 21]),
            found("vEthernet (WSL)", [172, 28, 80, 1]),
        ]);
        let chosen = |name: &str, address: [u8; 4]| {
            let pick = Pick {
                name: name.to_owned(),
                address: address.into(),
            };
            let current = Some([192, 168, 1, 20].into());
            choose(&networks, Some(&pick), current)
                .unwrap()
                .address
                .octets()
        };

        assert_eq!(chosen("Ethernet", [192, 168, 2, 21]), [192, 168, 2, 21]);
        assert_eq!(chosen("Ethernet", [192, 168, 2, 99]), [192, 168, 2, 20]);
        assert_eq!(
            chosen("vEthernet (WSL)", [172, 28, 80, 1]),
            [172, 28, 80, 1]
        );
        assert_eq!(chosen("Gone", [192, 168, 2, 21]), [192, 168, 1, 20]);
    }

    #[test]
    fn a_network_that_goes_and_comes_back_is_taken_up_again() {
        let wifi = found("Wi-Fi", [192, 168, 1, 20]);
        let work = found("Work", [10, 8, 0, 2]);
        let others = [
            found("vEthernet (WSL)", [172, 28, 80, 1]),
            found("docker0", [172, 17, 0, 1]),
            found("Ethernet", [169, 254, 7, 7]),
            Found {
                direct: true,
                ..found("Office", [192, 168, 90, 2])
            },
        ];
        let mut current = None;
        let mut step = |real: &[&Found]| {
            let mut all = others.to_vec();
            all.extend(real.iter().map(|found| (*found).clone()));
            let networks = ranked(all);
            let chosen = choose(&networks, None, current).map(|network| network.name.clone());
            current = choose(&networks, None, current).map(|network| network.address);
            chosen
        };

        assert_eq!(step(&[&wifi]).as_deref(), Some("Wi-Fi"));
        assert_eq!(step(&[]), None);
        assert_eq!(step(&[&wifi]).as_deref(), Some("Wi-Fi"));
        assert_eq!(step(&[&work]).as_deref(), Some("Work"));
        assert_eq!(step(&[&work, &wifi]).as_deref(), Some("Wi-Fi"));
    }

    #[test]
    fn a_vpn_does_not_take_the_remote_off_a_card_behind_a_switch() {
        let wsl = found("vEthernet (WSL)", [172, 28, 80, 1]);
        let card = found("vEthernet (External)", [192, 168, 1, 20]);
        let moved = found("vEthernet (External)", [172, 20, 0, 1]);
        let vpn = found("Mullvad", [10, 64, 0, 2]);
        let routed = |found: &Found| Found {
            routed: true,
            ..found.clone()
        };
        let bridges = Bridges::default();
        let chosen = |mut found: Vec<Found>| {
            bridges.mark(&mut found);
            choose(&ranked(found), None, Some(card.address)).map(|network| network.name.clone())
        };

        assert_eq!(chosen(vec![wsl.clone(), card.clone()]), None);
        assert_eq!(
            chosen(vec![wsl.clone(), routed(&card)]).as_deref(),
            Some("vEthernet (External)")
        );
        assert_eq!(
            chosen(vec![wsl.clone(), card.clone(), routed(&vpn)]).as_deref(),
            Some("vEthernet (External)")
        );
        assert_eq!(chosen(vec![wsl, moved]), None);
    }

    #[test]
    fn two_equal_networks_do_not_take_turns() {
        let wifi = found("Wi-Fi", [192, 168, 1, 20]);
        let cable = found("Ethernet", [192, 168, 1, 21]);
        let routed = |found: &Found| Found {
            routed: true,
            ..found.clone()
        };
        let first = ranked(vec![cable.clone(), routed(&wifi)]);
        assert_eq!(first[0].name, "Wi-Fi");
        let current = Some(first[0].address);
        let after = ranked(vec![routed(&cable), wifi]);
        assert_eq!(choose(&after, None, current).unwrap().name, "Wi-Fi");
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
