mod transfer;
pub use transfer::{Handshake, SharedMap};
use sim::{Act, Order};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

pub const PORT: u16 = 24680;
pub const DELAY: u32 = 3;
// The handshake carries the host's survival difficulty.
const HELLO: &[u8; 8] = b"PLASTI18";
const LARGEST: usize = 1 << 20;
const MOST_ORDERS: usize = 64;
const PATIENCE: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    pub count: u32,
    pub seed: u64,
    pub difficulty: sim::Difficulty,
}

#[derive(Default)]
pub struct Turn {
    pub tick: u32,
    pub check: Option<(u32, u64)>,
    pub orders: Vec<Order>,
}

pub fn encode(turn: &Turn) -> Vec<u8> {
    encode_turn(turn, false)
}

fn encode_turn(turn: &Turn, coop: bool) -> Vec<u8> {
    let mut out = vec![0; 4];
    out.extend(turn.tick.to_le_bytes());
    let (at, sum) = turn.check.unwrap_or((u32::MAX, 0));
    out.extend(at.to_le_bytes());
    out.extend(sum.to_le_bytes());
    out.extend((turn.orders.len().min(MOST_ORDERS) as u16).to_le_bytes());
    for order in turn.orders.iter().take(MOST_ORDERS) {
        let (kind, x, z, what) = match order.act {
            Act::Halt => (0u8, 0, 0, 0),
            Act::March { x, z } => (1, x, z, 0),
            Act::Formation { .. } => (14, 0, 0, 0),
            Act::Hunt { x, z } => (2, x, z, 0),
            Act::Build { make, x, z } => (3, x, z, make as u16),
            Act::Wall { start: [x, z], .. } => (12, x, z, 0),
            Act::TrainInfantry { site, kind } => (13, kind as i32, 0, site),
            Act::TrainVehicle { site, kind } => (11, kind as i32, 0, site),
            Act::Train { site } => (4, 0, 0, site),
            Act::Cancel { site } => (5, 0, 0, site),
            Act::Rally { site, x, z } => (6, x, z, site),
            Act::Gather { pile } => (7, 0, 0, pile),
            Act::Work { site } => (8, 0, 0, site),
            Act::Upgrade { site, weapon } => (9, weapon as i32, 0, site),
        };
        out.push(if coop { kind | (order.army << 6) } else { kind });
        out.extend(x.to_le_bytes());
        out.extend(z.to_le_bytes());
        out.extend(what.to_le_bytes());
        if let Act::Wall { end, .. } = order.act {
            for coord in end { out.extend(coord.to_le_bytes()); }
        }
        out.extend((order.units.len() as u16).to_le_bytes());
        for u in &order.units {
            out.extend(u.to_le_bytes());
        }
        if let Act::Formation { ref slots } = order.act {
            for [x, z] in slots {
                out.extend(x.to_le_bytes());
                out.extend(z.to_le_bytes());
            }
        }
    }
    let size = out.len() as u32 - 4;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
}

pub fn decode(data: &[u8], army: u8) -> Option<Turn> {
    decode_turn(data, army, false)
}

fn decode_turn(data: &[u8], army: u8, coop: bool) -> Option<Turn> {
    let mut r = Reader(data);
    let tick = u32::from_le_bytes(r.take()?);
    let at = u32::from_le_bytes(r.take()?);
    let sum = u64::from_le_bytes(r.take()?);
    let count = u16::from_le_bytes(r.take()?) as usize;
    if count > MOST_ORDERS {
        return None;
    }
    let mut orders = Vec::with_capacity(count);
    for _ in 0..count {
        let [kind] = r.take()?;
        // Only the host may assign a player to orders in a merged co-op turn.
        let (army, kind) = if coop { (kind >> 6, kind & 63) } else { (army, kind) };
        let x = i32::from_le_bytes(r.take()?);
        let z = i32::from_le_bytes(r.take()?);
        let what = u16::from_le_bytes(r.take()?);
        let mut act = match kind {
            0 => Act::Halt,
            1 => Act::March { x, z },
            14 => Act::Formation { slots: Vec::new() },
            2 => Act::Hunt { x, z },
            3 => Act::Build { make: u8::try_from(what).ok()?, x, z },
            12 => Act::Wall { start: [x, z], end: [i32::from_le_bytes(r.take()?), i32::from_le_bytes(r.take()?)] },
            13 => Act::TrainInfantry { site: what, kind: [sim::Kind::Soldier].into_iter().chain(sim::Kind::SPECIALISTS).find(|&k| k as i32 == x)? },
            11 => Act::TrainVehicle { site: what, kind: sim::Kind::ARMOR.into_iter().find(|&k| k as i32 == x)? },
            4 => Act::Train { site: what },
            5 => Act::Cancel { site: what },
            6 => Act::Rally { site: what, x, z },
            7 => Act::Gather { pile: what },
            8 => Act::Work { site: what },
            9 => Act::Upgrade { site: what, weapon: *sim::TowerWeapon::ALL.get(usize::try_from(x).ok()?)? },
            _ => return None,
        };
        let size = u16::from_le_bytes(r.take()?) as usize;
        if size > sim::MAX_UNITS {
            return None;
        }
        let mut units = Vec::with_capacity(size);
        for _ in 0..size {
            units.push(u16::from_le_bytes(r.take()?));
        }
        if let Act::Formation { slots } = &mut act {
            for _ in 0..size {
                slots.push([i32::from_le_bytes(r.take()?), i32::from_le_bytes(r.take()?)]);
            }
        }
        orders.push(Order { army, units, act });
    }
    r.0.is_empty().then_some(Turn { tick, check: (at != u32::MAX).then_some((at, sum)), orders })
}

enum Packet {
    Start,
    Squad(u8, u8),
    Turn(Turn),
}

pub struct Link {
    pub side: u8,
    pub players: u8,
    pub slot: u8,
    extra: Vec<Link>,
    pub map: Option<SharedMap>,
    send: Sender<Vec<u8>>,
    receive: Receiver<Packet>,
    mine: VecDeque<Turn>,
    theirs: VecDeque<Turn>,
    sums: VecDeque<(u32, u64)>,
    checks: Vec<(u32, u64)>,
    pub trouble: Option<&'static str>,
}

fn start(stream: TcpStream, side: u8) -> std::io::Result<Link> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(None)?;
    stream.set_write_timeout(None)?;
    let (send, outgoing) = channel::<Vec<u8>>();
    let (deliver, receive) = channel();
    let mut writer = stream.try_clone()?;
    let mut reader = stream;
    std::thread::spawn(move || {
        while let Ok(data) = outgoing.recv() {
            if writer.write_all(&data).is_err() {
                break;
            }
        }
        let _ = writer.shutdown(std::net::Shutdown::Both);
    });
    std::thread::spawn(move || {
        let mut coop = false;
        let mut size = [0; 4];
        let mut data = Vec::new();
        while reader.read_exact(&mut size).is_ok() {
            let size = u32::from_le_bytes(size) as usize;
            // A zero-length frame is the host's start signal, ahead of turn zero.
            if size == 0 {
                if side != 1 || deliver.send(Packet::Start).is_err() { break; }
                continue;
            }
            if size > LARGEST {
                break;
            }
            data.resize(size, 0);
            if reader.read_exact(&mut data).is_err() {
                break;
            }
            if side == 1 && size == 2 {
                coop = true;
                if deliver.send(Packet::Squad(data[0], data[1])).is_err() { break; }
                continue;
            }
            let Some(turn) = (if coop { decode_turn(&data, 0, true) } else { decode(&data, 1 - side) }) else { break };
            if deliver.send(Packet::Turn(turn)).is_err() {
                break;
            }
        }
        let _ = reader.shutdown(std::net::Shutdown::Both);
    });
    let empty = || (0..DELAY).map(|tick| Turn { tick, ..Default::default() }).collect();
    Ok(Link { side, players: 1, slot: 0, extra: Vec::new(), map: None, send, receive, mine: empty(), theirs: empty(), sums: VecDeque::new(), checks: Vec::new(), trouble: None })
}

impl Link {
    pub fn lobby_started(&mut self) -> Result<bool, String> {
        match self.receive.try_recv() {
            Ok(Packet::Start) if self.side == 1 && !self.map.as_ref().is_some_and(|m| m.survival) => Ok(true),
            Ok(Packet::Squad(slot, players)) if self.side == 1 && self.map.as_ref().is_some_and(|m| m.survival)
                && (2..=4).contains(&players) && slot > 0 && slot < players => {
                self.slot = slot;
                self.players = players;
                Ok(true)
            }
            Ok(_) => Err("Unexpected message in lobby".into()),
            Err(TryRecvError::Empty) => Ok(false),
            Err(TryRecvError::Disconnected) => Err("The other player left the lobby".into()),
        }
    }

    pub fn plan(&mut self, tick: u32, mut orders: Vec<Order>, check: Option<(u32, u64)>) {
        orders.truncate(MOST_ORDERS);
        if let Some(sum) = check {
            self.sums.push_back(sum);
            if self.sums.len() > 64 {
                self.sums.pop_front();
            }
        }
        let turn = Turn { tick: tick + DELAY, check, orders };
        // The co-op host broadcasts a single authoritative turn once every squad has submitted.
        if (self.side == 1 || self.players == 1) && self.send.send(encode(&turn)).is_err() {
            self.trouble = Some("Your friend has left the battle");
        }
        self.mine.push_back(turn);
    }

    fn collect_turns(&mut self, tick: u32) -> Option<()> {
        loop {
            match self.receive.try_recv() {
                Ok(Packet::Turn(turn)) => {
                    self.checks.extend(turn.check);
                    self.theirs.push_back(turn);
                }
                Ok(Packet::Start | Packet::Squad(..)) => {
                    self.trouble = Some("Unexpected start signal during battle");
                    return None;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.theirs.is_empty() {
                        self.trouble = Some("Your friend has left the battle");
                    }
                    break;
                }
            }
        }
        let sums = &self.sums;
        let mut differ = false;
        self.checks.retain(|(at, sum)| match sums.iter().find(|s| s.0 == *at) {
            Some(own) => {
                differ |= own.1 != *sum;
                false
            }
            None => true,
        });
        if differ {
            self.trouble = Some("The two games stopped matching, so the battle has ended");
        }
        if self.theirs.front()?.tick != tick {
            self.trouble = Some("The two games lost step, so the battle has ended");
            return None;
        }
        Some(())
    }

    pub fn orders(&mut self, tick: u32) -> Option<Vec<Order>> {
        self.collect_turns(tick)?;
        if self.mine.front()?.tick != tick {
            self.trouble = Some("The games lost step, so the battle has ended");
            return None;
        }
        for peer in &mut self.extra {
            peer.sums.clone_from(&self.sums);
            let ready = peer.collect_turns(tick);
            if peer.trouble.is_some() { self.trouble = peer.trouble; return None; }
            ready?;
        }
        let (mut mine, theirs) = (self.mine.pop_front()?, self.theirs.pop_front()?);
        if self.players > 1 {
            if self.side == 1 { return Some(theirs.orders); }
            for order in &mut mine.orders { order.army = 0; }
            // Guest identities come from socket order, never from a client payload.
            mine.orders.extend(theirs.orders);
            for (index, peer) in self.extra.iter_mut().enumerate() {
                let mut submitted = peer.theirs.pop_front()?;
                for order in &mut submitted.orders { order.army = index as u8 + 2; }
                mine.orders.extend(submitted.orders);
            }
            mine.orders.truncate(MOST_ORDERS);
            if tick >= DELAY {
                let frame = encode_turn(&mine, true);
                if frame.len() > LARGEST + 4 || std::iter::once(&self.send).chain(self.extra.iter().map(|p| &p.send))
                    .any(|sender| sender.send(frame.clone()).is_err()) {
                    self.trouble = Some("Could not synchronize all squads");
                    return None;
                }
            }
            return Some(mine.orders);
        }
        let (mut first, second) = if self.side == 0 { (mine.orders, theirs.orders) } else { (theirs.orders, mine.orders) };
        first.extend(second);
        Some(first)
    }
}

fn greeting(version: &str, game: Match) -> Vec<u8> {
    let mut out = HELLO.to_vec();
    let mut name = [0; 24];
    let size = version.len().min(24);
    name[..size].copy_from_slice(&version.as_bytes()[..size]);
    out.extend(name);
    out.extend(game.count.to_le_bytes());
    out.extend(game.seed.to_le_bytes());
    out.push(game.difficulty as u8);
    out
}

fn meet(stream: &mut TcpStream, version: &str, game: Match) -> Result<Match, String> {
    let lost = |_| "The connection was lost".to_string();
    stream.set_nonblocking(false).map_err(lost)?;
    stream.set_read_timeout(Some(PATIENCE)).map_err(lost)?;
    stream.set_write_timeout(Some(PATIENCE)).map_err(lost)?;
    stream.write_all(&greeting(version, game)).map_err(lost)?;
    let mut theirs = [0; 44];
    stream.read_exact(&mut theirs).map_err(lost)?;
    if theirs[..8] != HELLO[..] {
        return Err("Incompatible game or multiplayer protocol".into());
    }
    if theirs[8..32] != greeting(version, game)[8..32] {
        return Err("You both need the same version of the game".into());
    }
    let count = u32::from_le_bytes(theirs[32..36].try_into().unwrap());
    let seed = u64::from_le_bytes(theirs[36..44].try_into().unwrap());
    let mut level = [0];
    stream.read_exact(&mut level).map_err(lost)?;
    let difficulty = *sim::Difficulty::ALL.get(level[0] as usize).ok_or("Unknown survival difficulty")?;
    Ok(Match { count, seed, difficulty })
}

pub struct Host {
    listener: TcpListener,
    game: Match,
    pub greet: Option<Handshake>,
    pub map: Option<SharedMap>,
    guests: Vec<Link>,
}

impl Host {
    pub fn new(game: Match, private: bool, path: Option<&std::path::Path>) -> Result<Host, String> {
        let listener = TcpListener::bind((if private { "127.0.0.1" } else { "0.0.0.0" }, PORT)).map_err(|e| format!("Could not host: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let map = path.map(SharedMap::open).transpose()?;
        let game = if map.as_ref().is_some_and(|m| m.survival) { Match { count: 0, ..game } } else { game };
        Ok(Host { listener, game, greet: None, guests: Vec::new(), map })
    }

    pub fn ready(&self) -> bool {
        !self.guests.is_empty() && self.greet.is_none()
    }

    pub fn players(&self) -> usize {
        self.guests.len() + 1
    }

    pub fn game(&self) -> Match { self.game }

    pub fn poll(&mut self, version: &'static str, launch: bool) -> Option<(Link, Match)> {
        self.guests.retain_mut(|peer| peer.lobby_started().is_ok());
        let coop = self.map.as_ref().is_some_and(|m| m.survival);
        if launch && self.ready() {
            let players = self.players() as u8;
            let mut guests = std::mem::take(&mut self.guests);
            for (i, peer) in guests.iter().enumerate() {
                let signal = if coop { vec![2, 0, 0, 0, i as u8 + 1, players] } else { vec![0; 4] };
                peer.send.send(signal).ok()?;
            }
            let mut link = guests.remove(0);
            if coop {
                link.players = players;
                link.extra = guests;
            }
            return Some((link, self.game));
        }
        if self.guests.len() >= if coop { 3 } else { 1 } { return None; }
        if let Some(greet) = &self.greet {
            match greet.answer.try_recv() {
                Ok(Ok((link, _))) => {
                    self.guests.push(link);
                    self.greet = None;
                    return None;
                }
                Err(TryRecvError::Empty) => return None,
                _ => self.greet = None,
            }
        }
        if let Ok((mut stream, _)) = self.listener.accept() {
            let game = self.game;
            let map = self.map.clone();
            self.greet = Some(Handshake::run(move |progress| {
                meet(&mut stream, version, game)?;
                transfer::offer(&mut stream, map.as_ref(), progress)?;
                let mut link = start(stream, 0).map_err(|e| e.to_string())?;
                link.map = map;
                Ok((link, game))
            }));
        }
        None
    }
}

pub fn join(address: &str, version: &'static str) -> Handshake {
    let address = address.trim().to_string();
    Handshake::run(move |progress| {
        let full = if address.contains(':') { address.clone() } else { format!("{address}:{PORT}") };
        let to: SocketAddr = full.to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or("That address doesn't look right")?;
        let mut stream = TcpStream::connect_timeout(&to, PATIENCE).map_err(|_| "No game found at that address")?;
        let game = meet(&mut stream, version, Match { count: 0, seed: 0, difficulty: sim::Difficulty::Easy })?;
        if game.count as usize > sim::MAX_UNITS {
            return Err("That game can't be joined".to_string());
        }
        let map = transfer::accept(&mut stream, progress)?;
        let mut link = start(stream, 1).map_err(|_| "The connection was lost")?;
        link.map = map;
        Ok((link, game))
    })
}

pub fn own_address() -> String {
    let find = || {
        let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect(("192.0.2.1", 9)).ok()?;
        Some(socket.local_addr().ok()?.ip().to_string())
    };
    find().unwrap_or("this computer's address".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Turn {
        let orders = vec![
            Order { army: 1, units: vec![1, 2, 700], act: Act::March { x: -5000, z: 77 } },
            Order { army: 1, units: vec![1, 700], act: Act::Formation { slots: vec![[-8000, 2000], [9000, -1200]] } },
            Order { army: 1, units: vec![], act: Act::Halt },
            Order { army: 1, units: vec![31], act: Act::Work { site: 2 } },
            Order { army: 1, units: vec![31], act: Act::Wall { start: [-42000, 1700], end: [-18000, -21000] } },
            Order { army: 1, units: vec![31], act: Act::Build { make: 2, x: -9, z: 8 } },
            Order { army: 1, units: vec![], act: Act::Train { site: 4 } },
            Order { army: 1, units: vec![], act: Act::TrainVehicle { site: 12, kind: sim::Kind::Tank } },
            Order { army: 1, units: vec![], act: Act::TrainVehicle { site: 12, kind: sim::Kind::Medic } },
            Order { army: 1, units: vec![], act: Act::Cancel { site: 5 } },
            Order { army: 1, units: vec![], act: Act::Rally { site: 6, x: 1, z: -2 } },
            Order { army: 1, units: vec![3], act: Act::Gather { pile: 7 } },
            Order { army: 1, units: vec![], act: Act::Upgrade { site: 8, weapon: sim::TowerWeapon::Sniper } },
        ];
        Turn { tick: 9, check: Some((6, 0xDEAD_BEEF_0123)), orders }
    }

    #[test]
    fn specialists_round_trip_and_reject_non_infantry() {
        let train = |kind| encode(&Turn { orders: vec![Order { army: 1, units: vec![], act: Act::TrainInfantry { site: 9, kind } }], ..Turn::default() });
        for role in sim::Kind::SPECIALISTS {
            let bytes = train(role);
            let turn = decode(&bytes[4..], 1).unwrap();
            assert!(matches!(turn.orders[0].act, Act::TrainInfantry { site: 9, kind } if kind == role));
        }
        assert!(decode(&train(sim::Kind::Tank)[4..], 1).is_none());
    }

    #[test]
    fn turns_survive_the_trip() {
        let data = encode(&sample());
        let turn = decode(&data[4..], 1).unwrap();
        assert_eq!((turn.tick, turn.check, turn.orders.len()), (9, Some((6, 0xDEAD_BEEF_0123)), 13));
        assert_eq!(encode(&turn), data);
    }

    fn pair() -> (Link, Link) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let guest = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (start(listener.accept().unwrap().0, 0).unwrap(), start(guest, 1).unwrap())
    }

    fn wait(link: &mut Link, tick: u32) -> Option<Vec<Order>> {
        for _ in 0..200 {
            if let Some(orders) = link.orders(tick) {
                return Some(orders);
            }
            if link.trouble.is_some() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    fn play(wrong: bool) -> (Link, Link) {
        let (mut a, mut b) = pair();
        for tick in 0..30 {
            let check = (tick % 10 == 5).then(|| (tick - 5, tick as u64));
            let other = check.map(|(t, s)| (t, s + (wrong && tick == 15) as u64));
            let order = |army| vec![Order { army, units: vec![tick as u16], act: Act::Halt }];
            a.plan(tick, order(0), check);
            b.plan(tick, order(1), other);
            let (one, two) = (wait(&mut a, tick), wait(&mut b, tick));
            if a.trouble.is_some() || b.trouble.is_some() {
                break;
            }
            let armies = |o: Option<Vec<Order>>| o.unwrap().iter().map(|o| (o.army, o.units.clone())).collect::<Vec<_>>();
            let one = armies(one);
            assert_eq!(one, armies(two));
            assert_eq!(one.len(), if tick < DELAY { 0 } else { 2 });
        }
        (a, b)
    }

    #[test]
    fn sugar_siege_four_player_lobby_and_private_orders() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let mut map = SharedMap::open(std::path::Path::new("art/sugar_siege/Sugar Siege.pbmap")).unwrap();
        map.name = "Survival transfer test".into(); // Force the download path.
        let game = Match { count: 0, seed: 7143, difficulty: sim::Difficulty::Impossible };
        let mut host = Host { listener, game, greet: None, guests: vec![], map: Some(map) };
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        let mut clients = vec![];
        for n in 2..=4 {
            let joining = join(&address, crate::VERSION);
            while host.players() < n {
                assert!(host.poll(crate::VERSION, false).is_none());
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
            let (mut client, received) = joining.answer.recv_timeout(PATIENCE).unwrap().unwrap();
            assert_eq!(received, game);
            assert!(!client.lobby_started().unwrap());
            assert!(client.map.as_ref().unwrap().downloaded);
            clients.push(client);
        }
        let (server, _) = host.poll(crate::VERSION, true).unwrap();
        for client in &mut clients {
            while !client.lobby_started().unwrap() {
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        clients.insert(0, server);
        let (scene, _) = crate::map::parse(&clients[0].map.as_ref().unwrap().bytes).unwrap();
        let mut battles = Vec::new();
        for (i, link) in clients.into_iter().enumerate() {
            assert_eq!((link.slot, link.players), (i as u8, 4));
            let mut battle = crate::battle::Battle::start(0, &scene.obstacles, 0, crate::DUEL, game.seed, Some(link), scene.setup.as_ref(), game.difficulty);
            assert_eq!(battle.side, 0);
            let squad = battle.board.swarm.as_ref().unwrap().squad(i as u8);
            for u in 0..52 { assert_eq!(battle.chosen(u), squad.contains(&u)); }
            assert_eq!(battle.board.builder[0], Some(i as u16));
            assert_eq!(battle.board.plastic[0], 1000);
            for _ in 0..i { battle.order(Order { army: 0, units: vec![], act: Act::Train { site: 0 } }); }
            let [x, z] = [[24,24], [-24,24], [-24,-24], [24,-24]][i];
            battle.order(Order { army: 0, units: vec![i as u16], act: Act::Build {
                make: sim::Make::Tower as u8, x: x * sim::ONE, z: z * sim::ONE,
            }});
            battles.push(battle);
        }
        while battles.iter().any(|b| b.board.sites.len() < 5) {
            assert!(std::time::Instant::now() < deadline);
            for b in battles.iter_mut().filter(|b| b.board.sites.len() < 5) {
                b.update(0.05);
                assert_eq!(b.trouble(), None);
            }
        }
        for b in &battles {
            let paid = b.board.player() as i32 * sim::Kind::Truck.cost();
            assert_eq!(b.board.plastic[0], 1000 - sim::Make::Tower.plan().cost - paid);
        }
        while battles.iter().any(|b| b.board.swarm.as_ref().unwrap().wave == 0) {
            assert!(std::time::Instant::now() < deadline, "stalled before the first wave");
            for b in &mut battles {
                b.update(0.1);
                assert_eq!(b.trouble(), None);
            }
            std::thread::yield_now();
        }
        for battle in battles {
            assert_eq!(battle.board.sites.len(), 5);
            assert!(battle.board.sites.iter().all(|s| s.army == 0));
            let slot = battle.board.player();
            assert_eq!(battle.board.sites[slot as usize + 1].owner, slot);
            assert!(battle.board.sites.iter().all(sim::Site::ready));
            assert_eq!(battle.board.builder[0], Some(slot as u16));
            assert_eq!(battle.board.count[1], 24 * 8);
            assert!(battle.board.count[0] > 52);
            assert_eq!(battle.board.swarm.as_ref().unwrap().units[52].owner, 1);
            if slot == 0 { assert_eq!(battle.board.plastic[0], 1000 - sim::Make::Tower.plan().cost + 60); }
        }
    }

    #[test]
    fn two_players_build_defenses_and_train_trucks_and_mortars_in_sync() {
        use crate::{DUEL, VERSION, battle::Battle, scene};
        let game = Match { count: 0, seed: 7143, difficulty: sim::Difficulty::Easy };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let mut host = Host { listener, game, greet: None, guests: Vec::new(), map: None };
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let wait_for = |host: &mut Host, ready| {
            while host.ready() != ready {
                assert!(host.poll(VERSION, false).is_none());
                assert!(std::time::Instant::now() < deadline, "lobby timed out");
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        assert!(host.poll(VERSION, true).is_none());
        let first = join(&address.to_string(), VERSION);
        wait_for(&mut host, true);
        drop(first.answer.recv_timeout(PATIENCE).unwrap().unwrap());
        wait_for(&mut host, false);
        let joining = join(&address.to_string(), VERSION);
        wait_for(&mut host, true);
        let (mut tan, joined) = joining.answer.recv_timeout(PATIENCE).unwrap().unwrap();
        for _ in 0..10 {
            assert!(host.poll(VERSION, false).is_none());
            assert!(!tan.lobby_started().unwrap());
        }
        let (green, hosted) = host.poll(VERSION, true).unwrap();
        while !tan.lobby_started().unwrap() {
            assert!(std::time::Instant::now() < deadline, "start signal timed out");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!((hosted, joined), (game, game));
        let arena = scene::Scene::arena();
        let mut peers = [green, tan].map(|link| Battle::new(0, &arena.obstacles, 0, DUEL, game.seed, Some(link)));
        for (side, peer) in peers.iter_mut().enumerate() {
            assert_eq!(peer.side as usize, side);
            assert_eq!(peer.selected_builder(), Some(side as u16));
            assert_eq!(peer.board.count, [1, 1]);
            assert!(peer.board.sites.is_empty());
            let [x, z] = if side == 0 { scene::HOME } else { scene::HOME.map(|v| -v) };
            peer.order(Order { army: peer.side, units: vec![side as u16], act: Act::Build { make: 0, x, z } });
        }
        let advance = |peers: &mut [Battle; 2], ready: fn(&Battle) -> bool| {
            while !peers.iter().all(ready) {
                assert!(std::time::Instant::now() < deadline, "match stalled");
                for peer in peers.iter_mut() {
                    peer.update(0.1);
                    assert_eq!(peer.trouble(), None);
                }
                std::thread::yield_now();
            }
        };
        advance(&mut peers, |p| p.board.sites.len() == 2 && p.board.sites.iter().all(sim::Site::ready));
        for peer in &mut peers {
            let site = peer.board.sites.iter().position(|s| s.army == peer.side).unwrap() as u16;
            peer.order(Order { army: peer.side, units: vec![], act: Act::Train { site } });
        }
        advance(&mut peers, |p| p.board.count == [2, 2]);
        for peer in &peers {
            assert!(peer.truck(2) && peer.truck(3));
            assert_eq!(peer.board.over, None);
        }
        for peer in &mut peers {
            let army = peer.side;
            let sign = if army == 0 { 1 } else { -1 };
            let defense = if army == 0 { sim::Make::Barricade } else { sim::Make::Mine };
            for (make, z) in [(sim::Make::Barracks, 36), (defense, 18)] {
                let act = Act::Build { make: make as u8, x: -86 * sim::ONE * sign, z: z * sim::ONE * sign };
                peer.order(Order { army, units: vec![army as u16], act });
            }
        }
        advance(&mut peers, |p| p.board.sites.len() == 6 && p.board.sites.iter().all(sim::Site::ready));
        for peer in &mut peers {
            let army = peer.side;
            let site = peer.board.sites.iter().position(|s| s.army == army && s.make == sim::Make::Barracks).unwrap() as u16;
            peer.order(Order { army, units: vec![], act: Act::TrainInfantry { site, kind: sim::Kind::Mortar } });
        }
        advance(&mut peers, |p| p.board.count == [3, 3]);
        for peer in &peers {
            assert_eq!(peer.units.iter().filter(|u| u.specialist() == Some(sim::Kind::Mortar)).count(), 2);
        }
    }

    #[test]
    fn both_players_receive_the_drawn_positions() {
        let (mut a, mut b) = pair();
        let slots = vec![[-15000, 3000], [7000, 9000], [13000, -8000]];
        let formation = Order { army: 1, units: vec![48, 49, 50], act: Act::Formation { slots: slots.clone() } };
        for tick in 0..=DELAY {
            a.plan(tick, vec![], None);
            b.plan(tick, if tick == 0 { vec![formation.clone()] } else { vec![] }, None);
            for peer in [&mut a, &mut b] {
                let orders = wait(peer, tick).unwrap();
                if tick == DELAY {
                    assert_eq!(orders.len(), 1);
                    assert_eq!(orders[0].units, formation.units);
                    assert!(matches!(&orders[0].act, Act::Formation { slots: s } if *s == slots));
                } else {
                    assert!(orders.is_empty());
                }
            }
        }
    }

    #[test]
    fn both_sides_get_the_same_orders() {
        let (a, b) = play(false);
        assert!(a.trouble.is_none() && b.trouble.is_none());
    }

    #[test]
    fn a_mismatch_is_noticed() {
        let (a, b) = play(true);
        assert!(a.trouble.or(b.trouble).unwrap().contains("stopped matching"));
    }

    #[test]
    fn leaving_is_noticed() {
        let (mut a, b) = play(false);
        drop(b);
        for tick in 30..40 {
            a.plan(tick, Vec::new(), None);
            wait(&mut a, tick);
        }
        assert!(a.trouble.unwrap().contains("left"));
    }

    #[test]
    fn broken_turns_are_refused() {
        let data = encode(&sample());
        for size in 0..data.len() - 4 {
            assert!(decode(&data[4..4 + size], 1).is_none());
        }
        let mut random = 7u32;
        for _ in 0..20000 {
            let junk: Vec<u8> = (0..random % 90).map(|i| {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223 + i);
                (random >> 24) as u8
            }).collect();
            decode(&junk, 0);
            random = random.wrapping_add(1);
        }
    }

    #[test]
    fn the_army_is_never_taken_from_the_message() {
        let data = encode(&sample());
        assert!(decode(&data[4..], 0).unwrap().orders.iter().all(|o| o.army == 0));
    }
}
