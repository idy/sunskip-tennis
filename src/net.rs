//! Native LAN Multiplayer (1v1 & 2v2, max 4 players, NO spectators).
//! Built on zero-dependency `std::net::UdpSocket` so it works seamlessly over BOTH:
//! - Standard Wi-Fi / Ethernet LANs (`192.168.x.255` + `255.255.255.255`)
//! - Gizlet Iroh Virtual LAN (`gizlet-lan`, `10.199.n.0/24`, directed broadcast `10.199.n.255`)
//!
//! Architecture:
//! - UDP 41277: IPv4 broadcast discovery (isolated from desktop `gizlet-server-host` UDP 41230)
//! - UDP 41278: Host-authoritative game room + 4-frame redundant input stream + lightweight rollback
// The browser build ships only the LAN stub, so the shared protocol types go unused there.
#![cfg_attr(target_os = "emscripten", allow(dead_code))]

use crate::courts::Court;
#[cfg(not(target_os = "emscripten"))]
use crate::tennis::{Controls, Game, Phase};
use crate::tennis::{MatchMode, Rules, MAX_PLAYERS};

pub const DISCOVERY_PORT: u16 = 41277;
pub const GAME_PORT: u16 = 41278;
pub const COMPAT_TAG: &str = "st2";
pub const COMPAT_VER: u16 = 200;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct RoomListing {
    pub addr: String, // "ip:port"
    pub room: String,
    pub mode: MatchMode,
    pub court: Court,
    pub players: u8,
    pub max_players: u8,
    pub in_match: bool,
    pub compatible: bool,
    pub ping_ms: u16,
    pub last_seen: f64,
}

impl RoomListing {
    pub fn joinable(&self) -> bool {
        self.compatible && !self.in_match && self.players < self.max_players
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub occupied: bool,
    pub is_cpu: bool,
    pub hero: usize,
    pub team: usize,
    pub ready: bool,
    pub ping_ms: u16,
    pub name: String,
}

impl Default for Seat {
    fn default() -> Self {
        Self {
            occupied: false,
            is_cpu: false,
            hero: 0,
            team: 0,
            ready: false,
            ping_ms: 0,
            name: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LobbyState {
    pub room_name: String,
    pub doubles: bool,
    pub court: Court,
    pub rules: Rules,
    pub specials: bool,
    pub in_match: bool,
    pub seed: u32,
    pub seats: [Seat; MAX_PLAYERS],
}

impl Default for LobbyState {
    fn default() -> Self {
        let mut seats: [Seat; MAX_PLAYERS] = Default::default();
        seats[0] = Seat {
            occupied: true,
            is_cpu: false,
            hero: 0,
            team: 0,
            ready: true,
            ping_ms: 0,
            name: "HOST".into(),
        };
        seats[1] = Seat {
            occupied: true,
            is_cpu: true,
            hero: 1,
            team: 1,
            ready: true,
            ping_ms: 0,
            name: "CPU".into(),
        };
        seats[2] = Seat {
            occupied: false,
            is_cpu: true,
            hero: 2,
            team: 0,
            ready: true,
            ping_ms: 0,
            name: "CPU".into(),
        };
        seats[3] = Seat {
            occupied: false,
            is_cpu: true,
            hero: 3,
            team: 1,
            ready: true,
            ping_ms: 0,
            name: "CPU".into(),
        };
        Self {
            room_name: "SUNSKIP".into(),
            doubles: true,
            court: Court::Bay,
            rules: Rules::Arcade(5),
            specials: true,
            in_match: false,
            seed: 2026,
            seats,
        }
    }
}

impl LobbyState {
    pub fn max_players(&self) -> u8 {
        if self.doubles {
            4
        } else {
            2
        }
    }

    pub fn human_count(&self) -> u8 {
        let limit = self.max_players() as usize;
        self.seats[..limit]
            .iter()
            .filter(|s| s.occupied && !s.is_cpu)
            .count() as u8
    }

    pub fn heroes(&self) -> [usize; MAX_PLAYERS] {
        [
            self.seats[0].hero,
            self.seats[1].hero,
            self.seats[2].hero,
            self.seats[3].hero,
        ]
    }

    pub fn humans_mask(&self) -> [bool; MAX_PLAYERS] {
        [
            self.seats[0].occupied && !self.seats[0].is_cpu,
            self.seats[1].occupied && !self.seats[1].is_cpu,
            self.doubles && self.seats[2].occupied && !self.seats[2].is_cpu,
            self.doubles && self.seats[3].occupied && !self.seats[3].is_cpu,
        ]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EmotePing {
    pub slot: usize,
    pub emote: u8,
    pub age: f32,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum NetNotice {
    Connected { slot: usize },
    Rejected(u8), // 1=Full, 2=InMatch, 3=BadVersion
    MatchStarted { seed: u32 },
    Disconnected,
    Emote { slot: usize, emote: u8 },
}

// =========================================================================
// Native UDP implementation (macOS, Linux, Gizlet OS ARM64, Windows)
// =========================================================================
#[cfg(not(target_os = "emscripten"))]
mod native {
    use super::*;
    use std::collections::HashMap;
    use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
    use std::time::{Duration, Instant};

    const MSG_JOIN_REQ: u8 = 1;
    const MSG_JOIN_ACK: u8 = 2;
    const MSG_LOBBY_STATE: u8 = 3;
    const MSG_LOBBY_ACT: u8 = 4;
    const MSG_START: u8 = 5;
    const MSG_INPUT: u8 = 6;
    const MSG_FRAME: u8 = 7;
    const MSG_EMOTE: u8 = 8;
    const MSG_LEAVE: u8 = 9;
    const MSG_PING: u8 = 10;

    /// Enumerate local IPv4 addresses + directed broadcast targets (Wi-Fi + Iroh `10.199.n.255`).
    pub fn local_ipv4_broadcasts() -> (Vec<Ipv4Addr>, Vec<Ipv4Addr>) {
        let mut locals = Vec::new();
        let mut broadcasts = Vec::new();
        #[cfg(unix)]
        {
            #[repr(C)]
            struct IfAddrs {
                ifa_next: *mut IfAddrs,
                ifa_name: *mut std::ffi::c_char,
                ifa_flags: u32,
                ifa_addr: *mut SockAddr,
                ifa_netmask: *mut SockAddr,
                ifa_ifu: *mut SockAddr,
                ifa_data: *mut std::ffi::c_void,
            }
            #[cfg(target_os = "macos")]
            #[repr(C)]
            struct SockAddr {
                sa_len: u8,
                sa_family: u8,
                sa_data: [u8; 14],
            }
            #[cfg(not(target_os = "macos"))]
            #[repr(C)]
            struct SockAddr {
                sa_family: u16,
                sa_data: [u8; 14],
            }
            extern "C" {
                fn getifaddrs(ifap: *mut *mut IfAddrs) -> i32;
                fn freeifaddrs(ifa: *mut IfAddrs);
            }
            const AF_INET: u16 = 2;
            const IFF_UP: u32 = 0x1;
            const IFF_LOOPBACK: u32 = 0x8;
            unsafe {
                let mut list: *mut IfAddrs = std::ptr::null_mut();
                if getifaddrs(&mut list) == 0 && !list.is_null() {
                    let mut cur = list;
                    while !cur.is_null() {
                        let ifa = &*cur;
                        if !ifa.ifa_addr.is_null()
                            && (ifa.ifa_flags & IFF_UP) != 0
                            && (ifa.ifa_flags & IFF_LOOPBACK) == 0
                            && ((*ifa.ifa_addr).sa_family as u16) == AF_INET
                        {
                            let d = (*ifa.ifa_addr).sa_data;
                            let ip = Ipv4Addr::new(d[2], d[3], d[4], d[5]);
                            if !ip.is_link_local() && !locals.contains(&ip) {
                                locals.push(ip);
                            }
                            if !ifa.ifa_netmask.is_null()
                                && ((*ifa.ifa_netmask).sa_family as u16) == AF_INET
                            {
                                let m = (*ifa.ifa_netmask).sa_data;
                                let mask = u32::from_be_bytes([m[2], m[3], m[4], m[5]]);
                                let ip_u = u32::from(ip);
                                // For point-to-point TUN (e.g. macOS utun gizlet-lan 10.199.n.x),
                                // ensure /24 directed broadcast 10.199.n.255 is always probed!
                                let bcast = if ip.octets()[0] == 10 && ip.octets()[1] == 199 {
                                    Ipv4Addr::new(10, 199, ip.octets()[2], 255)
                                } else if mask != 0 && mask != u32::MAX {
                                    Ipv4Addr::from(ip_u | !mask)
                                } else {
                                    Ipv4Addr::new(
                                        ip.octets()[0],
                                        ip.octets()[1],
                                        ip.octets()[2],
                                        255,
                                    )
                                };
                                if !broadcasts.contains(&bcast) {
                                    broadcasts.push(bcast);
                                }
                            }
                        }
                        cur = ifa.ifa_next;
                    }
                    freeifaddrs(list);
                }
            }
        }
        if !broadcasts.contains(&Ipv4Addr::BROADCAST) {
            broadcasts.push(Ipv4Addr::BROADCAST);
        }
        if !broadcasts.contains(&Ipv4Addr::LOCALHOST) {
            broadcasts.push(Ipv4Addr::LOCALHOST);
        }
        (locals, broadcasts)
    }

    fn encode_str(buf: &mut Vec<u8>, s: &str, max_len: usize) {
        let bytes: Vec<u8> = s.as_bytes().iter().copied().take(max_len).collect();
        buf.push(bytes.len() as u8);
        buf.extend_from_slice(&bytes);
    }

    fn decode_str(data: &[u8], pos: &mut usize) -> Option<String> {
        let len = *data.get(*pos)? as usize;
        *pos += 1;
        let slice = data.get(*pos..*pos + len)?;
        *pos += len;
        Some(String::from_utf8_lossy(slice).into_owned())
    }

    fn encode_rules(r: Rules) -> (u8, u8) {
        match r {
            Rules::Arcade5 => (0, 5),
            Rules::Arcade(g) => (0, g),
            Rules::Classic { games_to_win } => (1, games_to_win),
        }
    }

    fn decode_rules(kind: u8, val: u8) -> Rules {
        if kind == 1 {
            Rules::Classic {
                games_to_win: val.max(1),
            }
        } else {
            Rules::Arcade(val.max(1))
        }
    }

    fn encode_lobby(lobby: &LobbyState) -> Vec<u8> {
        let mut out = Vec::with_capacity(128);
        out.push(MSG_LOBBY_STATE);
        encode_str(&mut out, &lobby.room_name, 16);
        out.push(lobby.doubles as u8);
        out.push(lobby.court.index() as u8);
        let (rk, rv) = encode_rules(lobby.rules);
        out.push(rk);
        out.push(rv);
        out.push(lobby.specials as u8);
        out.push(lobby.in_match as u8);
        out.extend_from_slice(&lobby.seed.to_le_bytes());
        for s in &lobby.seats {
            let flags = (s.occupied as u8)
                | ((s.is_cpu as u8) << 1)
                | ((s.ready as u8) << 2)
                | (((s.team as u8) & 1) << 3);
            out.push(flags);
            out.push(s.hero as u8);
            out.extend_from_slice(&s.ping_ms.to_le_bytes());
            encode_str(&mut out, &s.name, 12);
        }
        out
    }

    fn decode_lobby(data: &[u8]) -> Option<LobbyState> {
        let mut pos = 1;
        let room_name = decode_str(data, &mut pos)?;
        let doubles = *data.get(pos)? != 0;
        pos += 1;
        let court = Court::from_index(*data.get(pos)? as usize);
        pos += 1;
        let rk = *data.get(pos)?;
        let rv = *data.get(pos + 1)?;
        pos += 2;
        let specials = *data.get(pos)? != 0;
        let in_match = *data.get(pos + 1)? != 0;
        pos += 2;
        let seed = u32::from_le_bytes(data.get(pos..pos + 4)?.try_into().ok()?);
        pos += 4;
        let mut seats: [Seat; MAX_PLAYERS] = Default::default();
        for seat in &mut seats {
            let flags = *data.get(pos)?;
            let hero = *data.get(pos + 1)? as usize % crate::roster::ROSTER_COUNT;
            let ping_ms = u16::from_le_bytes(data.get(pos + 2..pos + 4)?.try_into().ok()?);
            pos += 4;
            let name = decode_str(data, &mut pos)?;
            *seat = Seat {
                occupied: flags & 1 != 0,
                is_cpu: flags & 2 != 0,
                ready: flags & 4 != 0,
                team: ((flags >> 3) & 1) as usize,
                hero,
                ping_ms,
                name,
            };
        }
        Some(LobbyState {
            room_name,
            doubles,
            court,
            rules: decode_rules(rk, rv),
            specials,
            in_match,
            seed,
            seats,
        })
    }

    /// Compact authoritative match snapshot (~135 bytes) embedded periodically to prevent any desync.
    fn encode_snapshot(game: &Game, out: &mut Vec<u8>) {
        out.extend_from_slice(&game.tick_count.to_le_bytes());
        out.push(game.score[0]);
        out.push(game.score[1]);
        out.push(game.games[0]);
        out.push(game.games[1]);
        out.push(match game.phase {
            Phase::Intro => 0,
            Phase::Serve => 1,
            Phase::Rally => 2,
            Phase::Point(w) => 10 + w as u8,
            Phase::Won(w) => 20 + w as u8,
        });
        out.push(game.server as u8);
        out.push(game.receiver_team as u8);
        out.extend_from_slice(&game.rally.to_le_bytes());
        out.extend_from_slice(&game.clock.to_le_bytes());
        out.extend_from_slice(&game.toss.to_le_bytes());
        for v in game.ball {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for p in &game.players {
            out.push(p.active as u8 | ((p.human as u8) << 1));
            for f in [p.x, p.z, p.vx, p.vz, p.energy, p.charge] {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
    }

    fn apply_snapshot(
        game: &mut Game,
        data: &[u8],
    ) -> Option<([f32; MAX_PLAYERS], [f32; MAX_PLAYERS])> {
        let mut pos = 0;
        let r_u32 = |d: &[u8], p: &mut usize| -> Option<u32> {
            let v = u32::from_le_bytes(d.get(*p..*p + 4)?.try_into().ok()?);
            *p += 4;
            Some(v)
        };
        let r_f32 = |d: &[u8], p: &mut usize| -> Option<f32> { Some(f32::from_bits(r_u32(d, p)?)) };
        let tick = r_u32(data, &mut pos)?;
        let s0 = *data.get(pos)?;
        let s1 = *data.get(pos + 1)?;
        let g0 = *data.get(pos + 2)?;
        let g1 = *data.get(pos + 3)?;
        let ph = *data.get(pos + 4)?;
        let srv = *data.get(pos + 5)? as usize % MAX_PLAYERS;
        let rcv = *data.get(pos + 6)? as usize % 2;
        pos += 7;
        let rally = r_u32(data, &mut pos)?;
        let clock = r_f32(data, &mut pos)?;
        let toss = r_f32(data, &mut pos)?;
        let bx = r_f32(data, &mut pos)?;
        let by = r_f32(data, &mut pos)?;
        let bz = r_f32(data, &mut pos)?;

        let mut old_x = [0.0f32; MAX_PLAYERS];
        let mut old_z = [0.0f32; MAX_PLAYERS];
        for i in 0..MAX_PLAYERS {
            old_x[i] = game.players[i].x;
            old_z[i] = game.players[i].z;
            let flags = *data.get(pos)?;
            pos += 1;
            let x = r_f32(data, &mut pos)?;
            let z = r_f32(data, &mut pos)?;
            let vx = r_f32(data, &mut pos)?;
            let vz = r_f32(data, &mut pos)?;
            let energy = r_f32(data, &mut pos)?;
            let charge = r_f32(data, &mut pos)?;
            game.players[i].active = flags & 1 != 0;
            game.players[i].human = flags & 2 != 0;
            game.players[i].x = x;
            game.players[i].z = z;
            game.players[i].vx = vx;
            game.players[i].vz = vz;
            game.players[i].energy = energy;
            game.players[i].charge = charge;
        }
        game.tick_count = tick;
        game.score = [s0, s1];
        game.games = [g0, g1];
        game.phase = match ph {
            0 => Phase::Intro,
            1 => Phase::Serve,
            2 => Phase::Rally,
            10 => Phase::Point(0),
            11 => Phase::Point(1),
            20 => Phase::Won(0),
            _ => Phase::Won(1),
        };
        game.server = srv;
        game.receiver_team = rcv;
        game.rally = rally;
        game.clock = clock;
        game.toss = toss;
        game.ball = [bx, by, bz];
        let mut dx = [0.0f32; MAX_PLAYERS];
        let mut dz = [0.0f32; MAX_PLAYERS];
        for i in 0..MAX_PLAYERS {
            dx[i] = old_x[i] - game.players[i].x;
            dz[i] = old_z[i] - game.players[i].z;
        }
        Some((dx, dz))
    }

    fn json_field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
        let pat = format!("\"{key}\":");
        let start = text.find(&pat)? + pat.len();
        let rest = text[start..].trim_start();
        if let Some(after_q) = rest.strip_prefix('"') {
            let end = after_q.find('"')?;
            Some(&after_q[..end])
        } else {
            let end = rest.find([',', '}']).unwrap_or(rest.len());
            Some(rest[..end].trim())
        }
    }

    pub struct RoomFinder {
        socket: UdpSocket,
        pub rooms: Vec<RoomListing>,
        nonce: u32,
        sent_at: HashMap<u32, Instant>,
        last_probe: Instant,
        epoch: Instant,
        discovery_port: u16,
    }

    impl RoomFinder {
        pub fn new() -> std::io::Result<Self> {
            Self::with_port(DISCOVERY_PORT)
        }

        pub fn with_port(discovery_port: u16) -> std::io::Result<Self> {
            let socket = UdpSocket::bind("0.0.0.0:0")?;
            socket.set_nonblocking(true)?;
            socket.set_broadcast(true)?;
            let now = Instant::now();
            Ok(Self {
                socket,
                rooms: Vec::new(),
                nonce: 1,
                sent_at: HashMap::new(),
                last_probe: now - Duration::from_secs(5),
                epoch: now,
                discovery_port,
            })
        }

        pub fn poll(&mut self) {
            let now = Instant::now();
            if now.duration_since(self.last_probe) >= Duration::from_millis(1400) {
                self.last_probe = now;
                self.nonce = self.nonce.wrapping_add(1).max(1);
                let msg = format!(
                    "{{\"sunskip-lan\":1,\"app\":\"io.gizlet.idy.sunskip-tennis\",\"compat\":\"{COMPAT_TAG}\",\"nonce\":{}}}",
                    self.nonce
                );
                self.sent_at.insert(self.nonce, now);
                if self.sent_at.len() > 16 {
                    self.sent_at
                        .retain(|_, t| now.duration_since(*t) < Duration::from_secs(6));
                }
                let (_, targets) = local_ipv4_broadcasts();
                for ip in targets {
                    let _ = self
                        .socket
                        .send_to(msg.as_bytes(), SocketAddrV4::new(ip, self.discovery_port));
                }
            }
            let mut buf = [0u8; 512];
            while let Ok((n, from)) = self.socket.recv_from(&mut buf) {
                let Ok(text) = std::str::from_utf8(&buf[..n]) else {
                    continue;
                };
                if !text.contains("\"sunskip-lan\":1") || !text.contains("\"room\":") {
                    continue;
                }
                let Some(room) = json_field(text, "room") else {
                    continue;
                };
                let port: u16 = json_field(text, "port")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(GAME_PORT);
                let players: u8 = json_field(text, "players")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1);
                let max_players: u8 = json_field(text, "max")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(4);
                let doubles = json_field(text, "mode") == Some("1");
                let court_idx: usize = json_field(text, "court")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let in_match = json_field(text, "in_match") == Some("1");
                let compat = json_field(text, "compat") == Some(COMPAT_TAG);
                let nonce: u32 = json_field(text, "nonce")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let ping_ms = self
                    .sent_at
                    .get(&nonce)
                    .map(|t| now.duration_since(*t).as_millis().min(999) as u16)
                    .unwrap_or(15);
                let addr = format!("{}:{}", from.ip(), port);
                let seen = now.duration_since(self.epoch).as_secs_f64();
                let entry = RoomListing {
                    addr: addr.clone(),
                    room: room.to_string(),
                    mode: if doubles {
                        MatchMode::Doubles
                    } else {
                        MatchMode::Singles
                    },
                    court: Court::from_index(court_idx),
                    players,
                    max_players,
                    in_match,
                    compatible: compat,
                    ping_ms,
                    last_seen: seen,
                };
                if let Some(existing) = self.rooms.iter_mut().find(|r| r.addr == addr) {
                    *existing = entry;
                } else {
                    self.rooms.push(entry);
                }
            }
            let now_secs = now.duration_since(self.epoch).as_secs_f64();
            self.rooms.retain(|r| now_secs - r.last_seen < 6.0);
            self.rooms.sort_by_key(|r| (!r.joinable(), r.ping_ms));
        }
    }

    struct ClientPeer {
        addr: SocketAddr,
        slot: usize,
        last_heard: Instant,
        latest_input: Controls,
        last_tick: u32,
    }

    pub struct HostSession {
        game_sock: UdpSocket,
        disc_sock: Option<UdpSocket>,
        pub game_port: u16,
        pub local_ips: Vec<Ipv4Addr>,
        pub lobby: LobbyState,
        peers: Vec<ClientPeer>,
        last_lobby_bcast: Instant,
        last_snap_tick: u32,
        pub notices: Vec<NetNotice>,
    }

    impl HostSession {
        pub fn start(room_name: &str, hero: usize, doubles: bool) -> std::io::Result<Self> {
            Self::start_on_ports(room_name, hero, doubles, GAME_PORT, DISCOVERY_PORT)
        }

        pub fn start_on_ports(
            room_name: &str,
            hero: usize,
            doubles: bool,
            preferred_game_port: u16,
            discovery_port: u16,
        ) -> std::io::Result<Self> {
            let game_sock = UdpSocket::bind(SocketAddrV4::new(
                Ipv4Addr::UNSPECIFIED,
                preferred_game_port,
            ))
            .or_else(|_| UdpSocket::bind("0.0.0.0:0"))?;
            game_sock.set_nonblocking(true)?;
            let game_port = game_sock.local_addr()?.port();

            let disc_sock =
                UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, discovery_port))
                    .ok()
                    .and_then(|s| {
                        s.set_nonblocking(true).ok()?;
                        s.set_broadcast(true).ok()?;
                        Some(s)
                    });
            let (local_ips, _) = local_ipv4_broadcasts();
            let mut lobby = LobbyState {
                room_name: room_name.chars().take(14).collect(),
                doubles,
                ..Default::default()
            };
            lobby.seats[0].name = room_name.chars().take(12).collect();
            lobby.seats[0].hero = hero % crate::roster::ROSTER_COUNT;
            Ok(Self {
                game_sock,
                disc_sock,
                game_port,
                local_ips,
                lobby,
                peers: Vec::new(),
                last_lobby_bcast: Instant::now(),
                last_snap_tick: 0,
                notices: Vec::new(),
            })
        }

        pub fn local_addr_label(&self) -> String {
            // Prefer Iroh gizlet-lan 10.199.n.x address when active!
            if let Some(iroh) = self
                .local_ips
                .iter()
                .find(|ip| ip.octets()[0] == 10 && ip.octets()[1] == 199)
            {
                return format!("Iroh LAN {iroh}:{}", self.game_port);
            }
            if let Some(ip) = self.local_ips.first() {
                return format!("LAN {ip}:{}", self.game_port);
            }
            format!("127.0.0.1:{}", self.game_port)
        }

        pub fn broadcast_lobby(&mut self) {
            let pkt = encode_lobby(&self.lobby);
            for peer in &self.peers {
                let _ = self.game_sock.send_to(&pkt, peer.addr);
            }
            self.last_lobby_bcast = Instant::now();
        }

        pub fn start_match(&mut self, seed: u32) {
            self.lobby.in_match = true;
            self.lobby.seed = seed;
            let mut pkt = Vec::with_capacity(24);
            pkt.push(MSG_START);
            pkt.extend_from_slice(&seed.to_le_bytes());
            pkt.push(self.lobby.doubles as u8);
            pkt.push(self.lobby.court.index() as u8);
            let (rk, rv) = encode_rules(self.lobby.rules);
            pkt.push(rk);
            pkt.push(rv);
            pkt.push(self.lobby.specials as u8);
            for s in &self.lobby.seats {
                pkt.push(s.hero as u8);
            }
            let mask: u8 = self
                .lobby
                .humans_mask()
                .iter()
                .enumerate()
                .fold(0, |acc, (i, &h)| acc | ((h as u8) << i));
            pkt.push(mask);
            for peer in &self.peers {
                let _ = self.game_sock.send_to(&pkt, peer.addr);
            }
        }

        pub fn return_to_lobby(&mut self) {
            self.lobby.in_match = false;
            self.broadcast_lobby();
        }

        pub fn send_emote(&mut self, slot: usize, emote: u8) {
            let pkt = [MSG_EMOTE, slot as u8, emote];
            for peer in &self.peers {
                let _ = self.game_sock.send_to(&pkt, peer.addr);
            }
            self.notices.push(NetNotice::Emote { slot, emote });
        }

        pub fn poll(&mut self) {
            // 1. Answer UDP discovery probes (Wi-Fi & Iroh `10.199.n.255`)
            if let Some(disc) = &self.disc_sock {
                let mut buf = [0u8; 256];
                while let Ok((n, from)) = disc.recv_from(&mut buf) {
                    let Ok(text) = std::str::from_utf8(&buf[..n]) else {
                        continue;
                    };
                    if !text.contains("\"sunskip-lan\":1") || text.contains("\"room\":") {
                        continue;
                    }
                    let nonce = json_field(text, "nonce").unwrap_or("0");
                    let clean_room = self.lobby.room_name.replace('"', "");
                    let reply = format!(
                        "{{\"sunskip-lan\":1,\"room\":\"{clean_room}\",\"mode\":{},\"court\":{},\"players\":{},\"max\":{},\"in_match\":{},\"port\":{},\"compat\":\"{COMPAT_TAG}\",\"nonce\":{nonce}}}",
                        self.lobby.doubles as u8,
                        self.lobby.court.index(),
                        self.lobby.human_count(),
                        self.lobby.max_players(),
                        self.lobby.in_match as u8,
                        self.game_port
                    );
                    let _ = disc.send_to(reply.as_bytes(), from);
                }
            }

            // 2. Receive client packets on game socket
            let now = Instant::now();
            let mut buf = [0u8; 512];
            while let Ok((n, from)) = self.game_sock.recv_from(&mut buf) {
                if n == 0 {
                    continue;
                }
                let pkt = &buf[..n];
                match pkt[0] {
                    MSG_JOIN_REQ if n >= 5 => {
                        let ver = u16::from_le_bytes([pkt[1], pkt[2]]);
                        let mut pos = 3;
                        let name = decode_str(pkt, &mut pos).unwrap_or_else(|| "GUEST".into());
                        let hero = pkt.get(pos).copied().unwrap_or(1) as usize
                            % crate::roster::ROSTER_COUNT;
                        if ver != COMPAT_VER {
                            let _ = self.game_sock.send_to(&[MSG_JOIN_ACK, 3, 0], from);
                            continue;
                        }
                        if let Some(existing) = self.peers.iter_mut().find(|p| p.addr == from) {
                            existing.last_heard = now;
                            let _ = self
                                .game_sock
                                .send_to(&[MSG_JOIN_ACK, 0, existing.slot as u8], from);
                            continue;
                        }
                        // Strictly NO spectators: reject if in match or all seats occupied by humans!
                        if self.lobby.in_match {
                            let _ = self.game_sock.send_to(&[MSG_JOIN_ACK, 2, 0], from);
                            continue;
                        }
                        let limit = self.lobby.max_players() as usize;
                        let free_slot = (1..limit)
                            .find(|&s| !self.lobby.seats[s].occupied || self.lobby.seats[s].is_cpu);
                        let Some(slot) = free_slot else {
                            let _ = self.game_sock.send_to(&[MSG_JOIN_ACK, 1, 0], from);
                            continue;
                        };
                        self.lobby.seats[slot] = Seat {
                            occupied: true,
                            is_cpu: false,
                            hero,
                            team: slot & 1,
                            ready: false,
                            ping_ms: 0,
                            name,
                        };
                        self.peers.push(ClientPeer {
                            addr: from,
                            slot,
                            last_heard: now,
                            latest_input: Controls::default(),
                            last_tick: 0,
                        });
                        let _ = self.game_sock.send_to(&[MSG_JOIN_ACK, 0, slot as u8], from);
                        self.broadcast_lobby();
                    }
                    MSG_LOBBY_ACT if n >= 5 => {
                        if let Some(peer) = self.peers.iter_mut().find(|p| p.addr == from) {
                            peer.last_heard = now;
                            let slot = peer.slot;
                            let hero = pkt[2] as usize % crate::roster::ROSTER_COUNT;
                            let ready = pkt[3] != 0;
                            let swap_team = pkt[4] != 0;
                            self.lobby.seats[slot].hero = hero;
                            self.lobby.seats[slot].ready = ready;
                            if swap_team && self.lobby.doubles {
                                // Swap into an open/CPU seat on the other team!
                                let want_team = 1 - (slot & 1);
                                if let Some(target) =
                                    [want_team, want_team + 2].into_iter().find(|&t| {
                                        t != 0
                                            && (!self.lobby.seats[t].occupied
                                                || self.lobby.seats[t].is_cpu)
                                    })
                                {
                                    let moving = self.lobby.seats[slot].clone();
                                    self.lobby.seats[slot] = Seat {
                                        occupied: true,
                                        is_cpu: true,
                                        hero: (slot + 1) % 8,
                                        team: slot & 1,
                                        ready: true,
                                        ping_ms: 0,
                                        name: "CPU".into(),
                                    };
                                    self.lobby.seats[target] = Seat {
                                        team: target & 1,
                                        ..moving
                                    };
                                    peer.slot = target;
                                    let _ = self
                                        .game_sock
                                        .send_to(&[MSG_JOIN_ACK, 0, target as u8], from);
                                }
                            }
                            self.broadcast_lobby();
                        }
                    }
                    MSG_INPUT if n >= 10 => {
                        if let Some(peer) = self.peers.iter_mut().find(|p| p.addr == from) {
                            peer.last_heard = now;
                            let base_tick = u32::from_le_bytes([pkt[2], pkt[3], pkt[4], pkt[5]]);
                            let count = pkt[6].min(4) as usize;
                            if count > 0 && n >= 7 + count * 3 {
                                let last_off = 7 + (count - 1) * 3;
                                let newest_tick = base_tick + (count as u32 - 1);
                                if newest_tick >= peer.last_tick {
                                    peer.last_tick = newest_tick;
                                    peer.latest_input = Controls::unpack([
                                        pkt[last_off],
                                        pkt[last_off + 1],
                                        pkt[last_off + 2],
                                    ]);
                                }
                            }
                        }
                    }
                    MSG_EMOTE if n >= 3 => {
                        if let Some(peer) = self.peers.iter_mut().find(|p| p.addr == from) {
                            peer.last_heard = now;
                            let slot = peer.slot;
                            let emote = pkt[2];
                            self.send_emote(slot, emote);
                        }
                    }
                    MSG_LEAVE => {
                        if let Some(idx) = self.peers.iter().position(|p| p.addr == from) {
                            let slot = self.peers.remove(idx).slot;
                            self.revert_slot_to_cpu(slot);
                            self.broadcast_lobby();
                        }
                    }
                    MSG_PING => {
                        if let Some(peer) = self.peers.iter_mut().find(|p| p.addr == from) {
                            peer.last_heard = now;
                        }
                        let _ = self.game_sock.send_to(pkt, from);
                    }
                    _ => {}
                }
            }

            // 3. Reap timed-out clients (> 8s) and gracefully hand their seat to CPU!
            let mut dropped = Vec::new();
            self.peers.retain(|p| {
                let alive = now.duration_since(p.last_heard) < Duration::from_secs(8);
                if !alive {
                    dropped.push(p.slot);
                }
                alive
            });
            for slot in dropped {
                self.revert_slot_to_cpu(slot);
            }
            if !self.lobby.in_match
                && now.duration_since(self.last_lobby_bcast) >= Duration::from_millis(500)
            {
                self.broadcast_lobby();
            }
        }

        fn revert_slot_to_cpu(&mut self, slot: usize) {
            self.lobby.seats[slot].is_cpu = true;
            self.lobby.seats[slot].ready = true;
            self.lobby.seats[slot].name = "CPU".into();
        }

        pub fn collect_inputs(&self, host_input: Controls) -> [Controls; MAX_PLAYERS] {
            let mut all = [Controls::default(); MAX_PLAYERS];
            all[0] = host_input;
            for peer in &self.peers {
                all[peer.slot] = peer.latest_input;
            }
            all
        }

        pub fn broadcast_frame(
            &mut self,
            game: &Game,
            inputs: [Controls; MAX_PLAYERS],
            force_snap: bool,
        ) {
            let need_snap = force_snap || game.tick_count.saturating_sub(self.last_snap_tick) >= 15;
            let mut pkt = Vec::with_capacity(if need_snap { 180 } else { 24 });
            pkt.push(MSG_FRAME);
            pkt.extend_from_slice(&game.tick_count.to_le_bytes());
            for inp in inputs {
                pkt.extend_from_slice(&inp.pack());
            }
            pkt.extend_from_slice(&game.state_hash().to_le_bytes());
            pkt.push(need_snap as u8);
            if need_snap {
                self.last_snap_tick = game.tick_count;
                encode_snapshot(game, &mut pkt);
            }
            for peer in &self.peers {
                let _ = self.game_sock.send_to(&pkt, peer.addr);
            }
        }
    }

    #[allow(dead_code)]
    pub struct ClientSession {
        sock: UdpSocket,
        host_addr: SocketAddr,
        pub slot: Option<usize>,
        pub lobby: LobbyState,
        pub ping_ms: u16,
        pub connected: bool,
        pub notices: Vec<NetNotice>,
        last_heard: Instant,
        last_ping: Instant,
        input_ring: [(u32, [u8; 3]); 4],
        input_len: usize,
        pub latest_frame_inputs: [Controls; MAX_PLAYERS],
        pub pending_snapshot: Option<Vec<u8>>,
        pub last_host_tick: u32,
        pub visual_offset: [[f32; 2]; MAX_PLAYERS],
    }

    impl ClientSession {
        pub fn connect(addr: &str, name: &str, hero: usize) -> std::io::Result<Self> {
            let target = if addr.contains(':') {
                addr.to_string()
            } else {
                format!("{addr}:{GAME_PORT}")
            };
            let host_addr: SocketAddr = target.parse().map_err(|e| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{e}"))
            })?;
            let sock = UdpSocket::bind("0.0.0.0:0")?;
            sock.set_nonblocking(true)?;
            let mut req = Vec::with_capacity(24);
            req.push(MSG_JOIN_REQ);
            req.extend_from_slice(&COMPAT_VER.to_le_bytes());
            encode_str(&mut req, name, 12);
            req.push(hero as u8);
            let _ = sock.send_to(&req, host_addr);
            let now = Instant::now();
            Ok(Self {
                sock,
                host_addr,
                slot: None,
                lobby: LobbyState::default(),
                ping_ms: 0,
                connected: false,
                notices: Vec::new(),
                last_heard: now,
                last_ping: now,
                input_ring: [(0, [0; 3]); 4],
                input_len: 0,
                latest_frame_inputs: [Controls::default(); MAX_PLAYERS],
                pending_snapshot: None,
                last_host_tick: 0,
                visual_offset: [[0.0; 2]; MAX_PLAYERS],
            })
        }

        pub fn my_team(&self) -> usize {
            self.slot.map(|s| s & 1).unwrap_or(0)
        }

        pub fn send_lobby_action(&self, hero: usize, ready: bool, swap_team: bool) {
            let Some(slot) = self.slot else { return };
            let pkt = [
                MSG_LOBBY_ACT,
                slot as u8,
                hero as u8,
                ready as u8,
                swap_team as u8,
            ];
            let _ = self.sock.send_to(&pkt, self.host_addr);
        }

        pub fn send_emote(&self, emote: u8) {
            let Some(slot) = self.slot else { return };
            let _ = self
                .sock
                .send_to(&[MSG_EMOTE, slot as u8, emote], self.host_addr);
        }

        pub fn send_input(&mut self, tick: u32, input: Controls) {
            let Some(slot) = self.slot else { return };
            // Team 1 plays from the near side locally, so mirror (x, z) into canonical court coords!
            let canonical = if self.my_team() == 1 {
                input.mirror_team1()
            } else {
                input
            };
            let packed = canonical.pack();
            if self.input_len < 4 {
                self.input_ring[self.input_len] = (tick, packed);
                self.input_len += 1;
            } else {
                self.input_ring.rotate_left(1);
                self.input_ring[3] = (tick, packed);
            }
            let mut pkt = Vec::with_capacity(24);
            pkt.push(MSG_INPUT);
            pkt.push(slot as u8);
            pkt.extend_from_slice(&self.input_ring[0].0.to_le_bytes());
            pkt.push(self.input_len as u8);
            for i in 0..self.input_len {
                pkt.extend_from_slice(&self.input_ring[i].1);
            }
            let _ = self.sock.send_to(&pkt, self.host_addr);
        }

        pub fn leave(&self) {
            let _ = self.sock.send_to(&[MSG_LEAVE], self.host_addr);
        }

        pub fn poll(&mut self) {
            let now = Instant::now();
            if now.duration_since(self.last_ping) >= Duration::from_secs(1) {
                self.last_ping = now;
                let stamp = (now.elapsed().as_millis() as u32).to_le_bytes();
                let _ = self.sock.send_to(
                    &[MSG_PING, stamp[0], stamp[1], stamp[2], stamp[3]],
                    self.host_addr,
                );
            }
            let mut buf = [0u8; 512];
            while let Ok((n, from)) = self.sock.recv_from(&mut buf) {
                if from != self.host_addr || n == 0 {
                    continue;
                }
                self.last_heard = now;
                let pkt = &buf[..n];
                match pkt[0] {
                    MSG_JOIN_ACK if n >= 3 => {
                        if pkt[1] == 0 {
                            let s = pkt[2] as usize % MAX_PLAYERS;
                            self.slot = Some(s);
                            self.connected = true;
                            self.notices.push(NetNotice::Connected { slot: s });
                        } else {
                            self.connected = false;
                            self.notices.push(NetNotice::Rejected(pkt[1]));
                        }
                    }
                    MSG_LOBBY_STATE => {
                        if let Some(lobby) = decode_lobby(pkt) {
                            self.lobby = lobby;
                        }
                    }
                    MSG_START if n >= 15 => {
                        let seed = u32::from_le_bytes([pkt[1], pkt[2], pkt[3], pkt[4]]);
                        self.lobby.doubles = pkt[5] != 0;
                        self.lobby.court = Court::from_index(pkt[6] as usize);
                        self.lobby.rules = decode_rules(pkt[7], pkt[8]);
                        self.lobby.specials = pkt[9] != 0;
                        self.lobby.in_match = true;
                        self.lobby.seed = seed;
                        let mask = pkt[14];
                        for i in 0..MAX_PLAYERS {
                            self.lobby.seats[i].hero =
                                pkt[10 + i] as usize % crate::roster::ROSTER_COUNT;
                            let h = (mask & (1 << i)) != 0;
                            self.lobby.seats[i].occupied =
                                h || i < self.lobby.max_players() as usize;
                            self.lobby.seats[i].is_cpu = !h;
                        }
                        self.notices.push(NetNotice::MatchStarted { seed });
                    }
                    MSG_FRAME if n >= 22 => {
                        let tick = u32::from_le_bytes([pkt[1], pkt[2], pkt[3], pkt[4]]);
                        if tick >= self.last_host_tick {
                            self.last_host_tick = tick;
                            for i in 0..MAX_PLAYERS {
                                let off = 5 + i * 3;
                                self.latest_frame_inputs[i] =
                                    Controls::unpack([pkt[off], pkt[off + 1], pkt[off + 2]]);
                            }
                            let has_snap = pkt[21] != 0;
                            if has_snap && n > 22 {
                                self.pending_snapshot = Some(pkt[22..].to_vec());
                            }
                        }
                    }
                    MSG_EMOTE if n >= 3 => {
                        self.notices.push(NetNotice::Emote {
                            slot: pkt[1] as usize % MAX_PLAYERS,
                            emote: pkt[2],
                        });
                    }
                    _ => {}
                }
            }
            if self.connected && now.duration_since(self.last_heard) > Duration::from_secs(9) {
                self.connected = false;
                self.notices.push(NetNotice::Disconnected);
            }
        }

        /// Reconcile client prediction with Host authoritative snapshot + smooth visual offset!
        pub fn reconcile(&mut self, game: &mut Game, dt: f32) {
            if let Some(snap) = self.pending_snapshot.take() {
                if let Some((dx, dz)) = apply_snapshot(game, &snap) {
                    for i in 0..MAX_PLAYERS {
                        if dx[i].hypot(dz[i]) < 2.2 {
                            self.visual_offset[i][0] =
                                (self.visual_offset[i][0] + dx[i]).clamp(-1.0, 1.0);
                            self.visual_offset[i][1] =
                                (self.visual_offset[i][1] + dz[i]).clamp(-1.0, 1.0);
                        }
                    }
                }
            }
            let decay = (-dt * 14.0).exp();
            for off in &mut self.visual_offset {
                off[0] *= decay;
                off[1] *= decay;
            }
        }
    }

    pub enum LanRole {
        None,
        Finding(RoomFinder),
        Hosting(HostSession),
        Joined(ClientSession),
    }

    impl LanRole {
        pub fn available() -> bool {
            true
        }
        pub fn is_hosting(&self) -> bool {
            matches!(self, LanRole::Hosting(_))
        }
    }
}

#[cfg(target_os = "emscripten")]
mod web_stub {
    pub enum LanRole {
        None,
    }
    impl LanRole {
        pub fn available() -> bool {
            false
        }
        pub fn is_hosting(&self) -> bool {
            false
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
pub use native::*;
#[cfg(target_os = "emscripten")]
pub use web_stub::*;

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn lan_discovery_4p_lobby_and_5th_player_rejection_no_spectators() {
        // Use ephemeral non-conflicting discovery port for parallel test safety
        let disc_port = 43277;
        let mut host = HostSession::start_on_ports("RIN_HOST", 0, true, 0, disc_port).unwrap();
        let addr = format!("127.0.0.1:{}", host.game_port);

        // 1. Test UDP broadcast discovery over loopback
        let mut finder = RoomFinder::with_port(disc_port).unwrap();
        for _ in 0..8 {
            finder.poll();
            host.poll();
            if !finder.rooms.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            finder
                .rooms
                .iter()
                .any(|r| r.room == "RIN_HOST" && r.max_players == 4),
            "Finder should discover host room"
        );

        // 2. Join 3 more players to fill 4/4 seats (2v2)
        let mut c1 = ClientSession::connect(&addr, "MIO", 1).unwrap();
        let mut c2 = ClientSession::connect(&addr, "KAI", 2).unwrap();
        let mut c3 = ClientSession::connect(&addr, "SORA", 3).unwrap();
        for _ in 0..20 {
            host.poll();
            c1.poll();
            c2.poll();
            c3.poll();
            if c1.connected && c2.connected && c3.connected {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(host.lobby.human_count(), 4);
        assert!(c1.slot.is_some() && c2.slot.is_some() && c3.slot.is_some());

        // 3. 5th player MUST be rejected with status 1 (RoomFull) — NO spectators!
        let mut c4 = ClientSession::connect(&addr, "EXTRA", 4).unwrap();
        for _ in 0..20 {
            host.poll();
            c4.poll();
            if !c4.notices.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!c4.connected);
        assert!(matches!(c4.notices.first(), Some(NetNotice::Rejected(1))));

        // 4. Start 2v2 match and verify authoritative snapshot + input convergence
        host.start_match(999);
        for _ in 0..10 {
            c1.poll();
            if c1.lobby.in_match {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(c1.lobby.in_match);

        let mut host_game = Game::new_custom(
            999,
            MatchMode::Doubles,
            host.lobby.court,
            host.lobby.rules,
            host.lobby.heroes(),
            host.lobby.humans_mask(),
            1,
            true,
            false,
        );
        let mut c1_game = host_game.clone();
        let step = 1.0 / 120.0;
        for tick in 0..40 {
            c1.send_input(
                tick,
                Controls {
                    x: 0.5,
                    drive: tick < 5,
                    ..Default::default()
                },
            );
            host.poll();
            let all = host.collect_inputs(Controls {
                drive: tick < 5,
                ..Default::default()
            });
            host_game.tick_multi(step, all);
            host.broadcast_frame(&host_game, all, tick == 39);
            c1.poll();
            c1.reconcile(&mut c1_game, step);
        }
        // Loopback UDP is delivered asynchronously on macOS: wait for the forced final snapshot.
        for _ in 0..100 {
            c1.poll();
            if c1.last_host_tick >= host_game.tick_count {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        c1.reconcile(&mut c1_game, step);
        assert_eq!(c1.last_host_tick, host_game.tick_count);
        assert_eq!(c1_game.score, host_game.score);
        assert!((c1_game.ball[0] - host_game.ball[0]).abs() < 0.05);
    }
}
