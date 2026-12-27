//! Playing together over a network.
//!
//! Everyone runs the whole game. One player is the host: the host's machine gathers what
//! everybody orders and hands it out again, one turn for every step of the rules, so all
//! worlds take the same steps in the same order. Now and then they compare notes, and if
//! one has drifted apart, the host sends a fresh copy of the world.
//!
//! What a guest sends is never trusted: it is bounded, and it can only move the guest's own people.

use cc_sim::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

/// Where a host listens for guests.
pub const PORT: u16 = 47115;
/// Where hosts call out that a table is laid.
pub const CALL: u16 = 47116;
/// Both sides must play by the same rules to the letter.
pub const RULES: u64 = {
    let b = env!("CC_RULES").as_bytes();
    let (mut n, mut i) = (0u64, 0);
    while i < b.len() {
        n = n * 10 + (b[i] - b'0') as u64;
        i += 1;
    }
    n
};
const MAGIC: &[u8; 8] = b"CLAYCRWN";
/// The largest message taken from the host (a whole world), and from a guest.
const BIG: usize = 64 << 20;
const SMALL: usize = 1 << 20;
/// Steps a guest may fall behind before everyone waits, and for how long they wait.
const LAG: u32 = 3 * TPS;
const PATIENCE: Duration = Duration::from_secs(20);
/// Steps between two comparisons.
const NOTES: u32 = 10 * TPS;
/// Orders taken from one guest for one step.
const BUSY: usize = 300;

/// What a match will be like, and who sits at the table. The host comes first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub people: Vec<Civ>,
    pub foes: usize,
    pub level: Difficulty,
    pub map: MapKind,
    pub size: i32,
    pub reveal: bool,
    pub collapse: bool,
    pub envoys: bool,
    /// The players are brothers from the start.
    pub together: bool,
}
impl Table {
    pub fn new(civ: Civ) -> Table {
        Table { people: vec![civ], foes: 1, level: Difficulty::Steady, map: MapKind::Riverlands, size: 128, reveal: false, collapse: true, envoys: true, together: false }
    }
    /// Seats still free for guests.
    pub fn room(&self) -> usize {
        MAX_PLAYERS - self.people.len()
    }
    /// Make the numbers fit: no more kings than seats, and somebody to play against.
    pub fn tidy(&mut self) {
        self.foes = self.foes.min(self.room()).max(if self.together || self.people.len() < 2 { 1 } else { 0 });
        if self.people.len() + self.foes > 4 {
            self.size = self.size.max(128);
        }
    }
    /// Take another people, unless someone has it already.
    fn take(&mut self, seat: usize, civ: Civ) {
        if seat < self.people.len() && !self.people.contains(&civ) {
            self.people[seat] = civ;
        }
    }
    pub fn world(&self, seed: u64) -> World {
        let mut rng = Rng(seed);
        let mut rest: Vec<Civ> = Civ::ALL.into_iter().filter(|c| !self.people.contains(c)).collect();
        let mut seats: Vec<Seat> = self.people.iter().map(|c| Seat { civ: *c, ai: None }).collect();
        for _ in 0..self.foes {
            seats.push(Seat { civ: rest.swap_remove(rng.below(rest.len() as i32) as usize), ai: Some(self.level) });
        }
        let mut w = World::new(Config { seed, map: self.map, size: self.size, seats, reveal: self.reveal, collapse: self.collapse });
        if self.together {
            for a in 0..self.people.len() as u8 {
                (0..a).for_each(|b| w.ally(a, b));
            }
        }
        w.court.closed = !self.envoys;
        w
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Say {
    /// Guest to host.
    Hello { rules: u64, civ: Civ },
    Civ(Civ),
    Cmds(Vec<Cmd>),
    Done { tick: u32, hash: Option<u64> },
    Pause(bool),
    /// Host to guest.
    Sorry(Refusal),
    Table { table: Table, seat: u8 },
    Begin { seat: u8, world: Vec<u8> },
    Turn(Vec<(u8, Cmd)>),
    Pace { paused: bool, speed: f32 },
    World(Vec<u8>),
    /// Guest to host: something to pass on to everyone, or to friends only.
    Speak { word: Word, all: bool },
    /// Host to guest: who said it is for the host to know.
    Heard { from: u8, word: Word, all: bool },
}
/// What players say to each other. No part of the match itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Word {
    Text(String),
    /// Look here.
    Look(V2),
}
/// The longest a message may be, in letters.
pub const BREATH: usize = 120;
/// Messages taken from one guest in five seconds.
const CHATTER: u8 = 8;
/// Can this letter be written?
pub fn legible(c: char) -> bool {
    !c.is_control() && c < '\u{180}'
}
impl Word {
    /// Cut to what can be shown, whoever sent it. Nothing, if nothing is left.
    fn clean(self, w: &World) -> Option<Word> {
        match self {
            Word::Text(t) => {
                let t: String = t.chars().filter(|c| legible(*c)).take(BREATH).collect();
                let t = t.trim();
                (!t.is_empty()).then(|| Word::Text(t.into()))
            }
            Word::Look(at) => w.map.inside(at.tx(), at.ty()).then_some(Word::Look(at)),
        }
    }
}
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Refusal {
    Full,
    Version,
}

/// One end of a connection. Reading and writing have a thread each, so nothing here ever waits.
struct Link {
    out: Sender<Arc<[u8]>>,
    inp: Receiver<Say>,
    gone: bool,
}
impl Link {
    fn new(sock: TcpStream, limit: usize) -> io::Result<Link> {
        sock.set_nonblocking(false)?;
        sock.set_nodelay(true)?;
        sock.set_write_timeout(Some(PATIENCE))?;
        let mut r = sock.try_clone()?;
        let mut w = sock;
        let (out, rx) = channel::<Arc<[u8]>>();
        let (tx, inp) = channel();
        std::thread::spawn(move || {
            for b in rx {
                if w.write_all(&b).is_err() {
                    break;
                }
            }
            // Said its last word: the other thread stops too.
            let _ = w.shutdown(Shutdown::Both);
        });
        std::thread::spawn(move || {
            let mut n = [0; 4];
            while r.read_exact(&mut n).is_ok() {
                let n = u32::from_le_bytes(n) as usize;
                if n > limit {
                    break;
                }
                let mut b = Vec::new();
                if !(&mut r).take(n as u64).read_to_end(&mut b).is_ok_and(|k| k == n) {
                    break;
                }
                match postcard::from_bytes(&b) {
                    Ok(s) => if tx.send(s).is_err() { break },
                    Err(_) => break,
                }
            }
            let _ = r.shutdown(Shutdown::Both);
        });
        Ok(Link { out, inp, gone: false })
    }
    fn pack(s: &Say) -> Arc<[u8]> {
        let b = postcard::to_allocvec(s).expect("messages serialise");
        [&(b.len() as u32).to_le_bytes()[..], &b].concat().into()
    }
    fn say(&self, s: &Say) {
        let _ = self.out.send(Self::pack(s));
    }
    fn hear(&mut self) -> Option<Say> {
        match self.inp.try_recv() {
            Ok(s) => Some(s),
            Err(e) => {
                self.gone |= e == TryRecvError::Disconnected;
                None
            }
        }
    }
}

struct Peer {
    link: Link,
    seat: u8,
    /// Has said who it is.
    known: bool,
    since: Instant,
    /// The last step it has taken, and when it last said so.
    done: u32,
    heard: Instant,
    /// When it last drew breath, and how much it has said since.
    spoke: (Instant, u8),
}

/// Something the players should be told.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Left(u8),
    Mended,
    /// Who said it, what, and whether to everyone.
    Word(u8, Word, bool),
}

pub struct Host {
    door: Option<TcpListener>,
    pub table: Table,
    sent: Option<Table>,
    peers: Vec<Peer>,
    call: Option<(UdpSocket, Vec<SocketAddr>)>,
    called: Option<Instant>,
    pub port: u16,
    pub paused: bool,
    pub speed: f32,
    /// Orders from guests, for the next step.
    queue: Vec<(u8, Cmd)>,
    hashes: VecDeque<(u32, u64)>,
    news: Vec<News>,
}

impl Host {
    /// Lay a table. `local` keeps it on this machine, for tests.
    pub fn open(civ: Civ, local: bool) -> Result<Host, String> {
        let at = if local { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        // Another game on this machine may already sit at the usual door.
        let door = (if local { 0..1 } else { PORT..PORT + 1 }).chain([0]).find_map(|p| TcpListener::bind((at, p)).ok()).ok_or("This machine does not let the game listen for guests")?;
        door.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = door.local_addr().map_err(|e| e.to_string())?.port();
        let call = UdpSocket::bind((at, 0)).ok().map(|s| {
            let _ = s.set_broadcast(true);
            let _ = s.set_nonblocking(true);
            let to = [Ipv4Addr::LOCALHOST, Ipv4Addr::BROADCAST].map(|a| SocketAddr::from((a, CALL)));
            (s, to[..if local { 1 } else { 2 }].to_vec())
        });
        Ok(Host { door: Some(door), table: Table::new(civ), sent: None, peers: Vec::new(), call, called: None, port, paused: false, speed: 1.0, queue: Vec::new(), hashes: VecDeque::new(), news: Vec::new() })
    }
    /// Before the match: let guests in and out, and keep everyone's table up to date.
    pub fn wait(&mut self) {
        if let Some(d) = &self.door {
            while let Ok((sock, _)) = d.accept() {
                // Strangers at the door do not get to fill the hall.
                if self.peers.len() < 2 * MAX_PLAYERS && let Ok(link) = Link::new(sock, SMALL) {
                    let now = Instant::now();
                    self.peers.push(Peer { link, seat: 0, known: false, since: now, done: 0, heard: now, spoke: (now, 0) });
                }
            }
        }
        for p in &mut self.peers {
            while let Some(s) = p.link.hear() {
                match s {
                    Say::Hello { rules, civ } if !p.known => {
                        if rules != RULES || self.table.room() == 0 {
                            p.link.say(&Say::Sorry(if rules != RULES { Refusal::Version } else { Refusal::Full }));
                            p.link.gone = true;
                            break;
                        }
                        let free = [civ].into_iter().chain(Civ::ALL).find(|c| !self.table.people.contains(c)).unwrap();
                        p.known = true;
                        p.seat = self.table.people.len() as u8;
                        self.table.people.push(free);
                    }
                    Say::Civ(c) if p.known => self.table.take(p.seat as usize, c),
                    _ => {}
                }
            }
            p.link.gone |= !p.known && p.since.elapsed() > Duration::from_secs(5);
        }
        while let Some(i) = self.peers.iter().position(|p| p.link.gone) {
            let p = self.peers.remove(i);
            if p.known {
                self.table.people.remove(p.seat as usize);
                self.peers.iter_mut().filter(|q| q.known && q.seat > p.seat).for_each(|q| q.seat -= 1);
            }
        }
        self.table.tidy();
        if self.sent.as_ref() != Some(&self.table) {
            for p in self.peers.iter().filter(|p| p.known) {
                p.link.say(&Say::Table { table: self.table.clone(), seat: p.seat });
            }
            self.sent = Some(self.table.clone());
        }
        if let Some((s, to)) = &self.call && self.called.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.called = Some(Instant::now());
            let mut b = MAGIC.to_vec();
            b.extend(RULES.to_le_bytes());
            b.extend(self.port.to_le_bytes());
            b.extend([self.table.people.len() as u8, self.table.people[0] as u8, self.table.map as u8]);
            for a in to {
                let _ = s.send_to(&b, a);
            }
        }
    }
    pub fn choose(&mut self, civ: Civ) {
        self.table.take(0, civ);
    }
    /// Shut the door and hand everyone the same world.
    pub fn begin(&mut self, seed: u64) -> World {
        self.wait();
        self.door = None;
        self.call = None;
        self.peers.retain(|p| p.known);
        let world = self.table.world(seed).save();
        for p in &mut self.peers {
            p.link.say(&Say::Begin { seat: p.seat, world: world.clone() });
            p.heard = Instant::now();
        }
        // The host starts from the copy as well, so that nobody has anything the others lack.
        World::load(&world).expect("a fresh world loads")
    }

    fn all(&self, s: &Say) {
        let b = Link::pack(s);
        for p in &self.peers {
            let _ = p.link.out.send(b.clone());
        }
    }
    pub fn pace(&mut self, paused: bool, speed: f32) {
        (self.paused, self.speed) = (paused, speed);
        self.all(&Say::Pace { paused, speed });
    }
    /// Pass something on to those it is meant for.
    fn relay(&mut self, w: &World, from: u8, word: Word, all: bool) {
        let Some(word) = word.clean(w) else { return };
        let meant = |to: u8| to != from && (all || w.friends(from, to));
        let b = Link::pack(&Say::Heard { from, word: word.clone(), all });
        for p in self.peers.iter().filter(|p| meant(p.seat)) {
            let _ = p.link.out.send(b.clone());
        }
        if meant(0) {
            self.news.push(News::Word(from, word, all));
        }
    }
    fn poll(&mut self, w: &World) {
        let (mut pause, mut said) = (None, Vec::new());
        for p in &mut self.peers {
            while let Some(s) = p.link.hear() {
                match s {
                    // Only the host appoints regents.
                    Say::Cmds(c) => self.queue.extend(c.into_iter().filter(|c| *c != Cmd::Regent).take(BUSY).map(|c| (p.seat, c))),
                    Say::Done { tick, hash } => {
                        p.done = tick.min(w.tick);
                        p.heard = Instant::now();
                        if let Some(h) = hash && self.hashes.iter().any(|x| x.0 == tick && x.1 != h) {
                            p.link.say(&Say::World(w.save()));
                        }
                    }
                    Say::Pause(on) => pause = Some(on),
                    Say::Speak { word, all } => {
                        if p.spoke.0.elapsed() > Duration::from_secs(5) {
                            p.spoke = (Instant::now(), 0);
                        }
                        p.spoke.1 = p.spoke.1.saturating_add(1);
                        if p.spoke.1 <= CHATTER {
                            said.push((p.seat, word, all));
                        }
                    }
                    _ => {}
                }
            }
            // Someone who says nothing for long while everybody waits is gone as well.
            p.link.gone |= !self.paused && w.tick > p.done + LAG && p.heard.elapsed() > PATIENCE;
        }
        for (from, word, all) in said {
            self.relay(w, from, word, all);
        }
        while let Some(i) = self.peers.iter().position(|p| p.link.gone) {
            let p = self.peers.remove(i);
            self.queue.push((p.seat, Cmd::Regent));
            self.news.push(News::Left(p.seat));
        }
        if let Some(on) = pause {
            self.pace(on, self.speed);
        }
    }
    fn turn(&mut self, mine: &mut Vec<Cmd>, tick: u32) -> Option<Vec<(u8, Cmd)>> {
        if self.peers.iter().any(|p| tick > p.done + LAG) {
            return None;
        }
        let t: Vec<(u8, Cmd)> = mine.drain(..).map(|c| (0, c)).chain(self.queue.drain(..)).collect();
        let s = Say::Turn(t);
        self.all(&s);
        let Say::Turn(t) = s else { unreachable!() };
        Some(t)
    }
    fn after(&mut self, w: &World) {
        if !self.peers.is_empty() && w.tick.is_multiple_of(NOTES) {
            self.hashes.push_back((w.tick, w.hash()));
            if self.hashes.len() > 8 {
                self.hashes.pop_front();
            }
        }
    }
}

pub struct Guest {
    asking: Option<Receiver<Result<TcpStream, String>>>,
    link: Option<Link>,
    civ: Civ,
    pub seat: u8,
    pub table: Option<Table>,
    pub failed: Option<String>,
    begun: Option<World>,
    turns: VecDeque<Vec<(u8, Cmd)>>,
    paused: bool,
    speed: f32,
    fresh: Option<World>,
    news: Vec<News>,
    said: Vec<(u8, Word, bool)>,
}
impl Guest {
    /// Knock at a door: a name or a number, with or without a port.
    pub fn join(to: &str, civ: Civ) -> Guest {
        let (tx, rx) = channel();
        let to = to.trim().to_string();
        std::thread::spawn(move || {
            let find = || -> Result<TcpStream, String> {
                let at = if to.contains(':') { to.to_socket_addrs() } else { (to.as_str(), PORT).to_socket_addrs() };
                let at = at.map_err(|_| format!("No machine called \"{to}\" was found"))?;
                let mut why = format!("No machine called \"{to}\" was found");
                for a in at {
                    match TcpStream::connect_timeout(&a, Duration::from_secs(5)) {
                        Ok(s) => return Ok(s),
                        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => why = format!("Nobody is hosting a game at {to}"),
                        Err(_) => why = format!("{to} does not answer. Its firewall may be closed to port {}", a.port()),
                    }
                }
                Err(why)
            };
            let _ = tx.send(find());
        });
        Guest { asking: Some(rx), link: None, civ, seat: 0, table: None, failed: None, begun: None, turns: VecDeque::new(), paused: false, speed: 1.0, fresh: None, news: Vec::new(), said: Vec::new() }
    }
    fn listen(&mut self) {
        if let Some(rx) = &self.asking && let Ok(r) = rx.try_recv() {
            self.asking = None;
            match r.and_then(|s| Link::new(s, BIG).map_err(|e| e.to_string())) {
                Ok(l) => {
                    l.say(&Say::Hello { rules: RULES, civ: self.civ });
                    self.link = Some(l);
                }
                Err(e) => self.failed = Some(e),
            }
        }
        let Some(l) = &mut self.link else { return };
        while let Some(s) = l.hear() {
            match s {
                Say::Sorry(Refusal::Full) => self.failed = Some("That table is full".into()),
                Say::Sorry(Refusal::Version) => self.failed = Some("The host plays another version of the game".into()),
                Say::Table { table, seat } => if (seat as usize) < table.people.len() && table.people.len() <= MAX_PLAYERS {
                    (self.table, self.seat) = (Some(table), seat);
                },
                Say::Begin { seat, world } => match World::load(&world) {
                    Ok(w) if (seat as usize) < w.cfg.seats.len() => (self.begun, self.seat) = (Some(w), seat),
                    _ => self.failed = Some("The host sent a world that does not open".into()),
                },
                Say::Turn(t) => self.turns.push_back(t),
                Say::Pace { paused, speed } if speed.is_finite() => (self.paused, self.speed) = (paused, speed.clamp(0.1, 10.0)),
                Say::World(b) => if let Ok(w) = World::load(&b) {
                    // Turns that came before it are part of it.
                    self.turns.clear();
                    self.fresh = Some(w);
                    self.news.push(News::Mended);
                },
                Say::Heard { from, word, all } if (from as usize) < MAX_PLAYERS => self.said.push((from, word, all)),
                _ => {}
            }
        }
        if l.gone && self.failed.is_none() {
            self.failed = Some("The host has left".into());
        }
    }
    /// Before the match. Gives the world once the host begins.
    pub fn wait(&mut self) -> Option<World> {
        self.listen();
        self.begun.take()
    }
    pub fn choose(&mut self, civ: Civ) {
        self.civ = civ;
        if let Some(l) = &self.link {
            l.say(&Say::Civ(civ));
        }
    }
    fn turn(&mut self, mine: &mut Vec<Cmd>) -> Option<Vec<(u8, Cmd)>> {
        if !mine.is_empty() && let Some(l) = &self.link {
            l.say(&Say::Cmds(std::mem::take(mine)));
        }
        self.turns.pop_front()
    }
    fn after(&mut self, w: &World) {
        let look = w.tick.is_multiple_of(NOTES);
        if (look || w.tick.is_multiple_of(5)) && let Some(l) = &self.link {
            l.say(&Say::Done { tick: w.tick, hash: look.then(|| w.hash()) });
        }
    }
}

/// A match in progress with others.
pub enum Session {
    Host(Box<Host>),
    Guest(Box<Guest>),
}
impl Session {
    /// Hear what the others have to say. A world comes back when ours has to be replaced.
    pub fn poll(&mut self, w: &World) -> Option<World> {
        match self {
            Session::Host(h) => {
                h.poll(w);
                None
            }
            Session::Guest(g) => {
                g.listen();
                let said = std::mem::take(&mut g.said).into_iter().filter(|s| s.0 < w.peoples());
                g.news.extend(said.filter_map(|(from, word, all)| Some(News::Word(from, word.clean(w)?, all))));
                g.fresh.take()
            }
        }
    }
    /// Say something to everyone, or to friends only.
    pub fn speak(&mut self, w: &World, word: Word, all: bool) {
        match self {
            Session::Host(h) => h.relay(w, 0, word, all),
            Session::Guest(g) => if let Some(l) = &g.link { l.say(&Say::Speak { word, all }) },
        }
    }
    /// Everyone's orders for the next step, or nothing if it has to wait.
    pub fn turn(&mut self, mine: &mut Vec<Cmd>, w: &World) -> Option<Vec<(u8, Cmd)>> {
        match self {
            Session::Host(h) => h.turn(mine, w.tick),
            Session::Guest(g) => g.turn(mine),
        }
    }
    pub fn after(&mut self, w: &World) {
        match self {
            Session::Host(h) => h.after(w),
            Session::Guest(g) => g.after(w),
        }
    }
    pub fn paused(&self) -> bool {
        match self {
            Session::Host(h) => h.paused,
            Session::Guest(g) => g.paused,
        }
    }
    pub fn speed(&self) -> f32 {
        match self {
            Session::Host(h) => h.speed,
            Session::Guest(g) => g.speed,
        }
    }
    /// Anyone may stop the match, and anyone may go on.
    pub fn pause(&mut self, on: bool) {
        match self {
            Session::Host(h) => h.pace(on, h.speed),
            Session::Guest(g) => if let Some(l) = &g.link { l.say(&Say::Pause(on)) },
        }
    }
    pub fn hosts(&self) -> bool {
        matches!(self, Session::Host(_))
    }
    /// How much faster than the clock to run: a guest with turns piling up catches up.
    pub fn hurry(&self) -> f32 {
        match self {
            Session::Host(_) => 1.0,
            Session::Guest(g) => 1.0 + (g.turns.len() as f32 - 3.0).max(0.0) * 0.08,
        }
    }
    /// The host is gone, and every turn it sent has been played.
    pub fn over(&self) -> bool {
        matches!(self, Session::Guest(g) if g.failed.is_some() && g.turns.is_empty())
    }
    pub fn news(&mut self) -> Vec<News> {
        match self {
            Session::Host(h) => std::mem::take(&mut h.news),
            Session::Guest(g) => std::mem::take(&mut g.news),
        }
    }
}

/// Go on without the others: computer kings stand in for every other player. Says for whom.
pub fn alone(w: &mut World, me: u8) -> Vec<u8> {
    let left: Vec<u8> = (0..w.peoples()).filter(|p| *p != me && w.ais[*p as usize].is_none()).collect();
    for p in &left {
        w.apply(*p, Cmd::Regent);
    }
    left
}

/// A table somewhere on this network.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub at: SocketAddr,
    pub people: u8,
    pub civ: Civ,
    pub map: MapKind,
    /// Plays by other rules, so it cannot be joined.
    pub foreign: bool,
}
/// Listens for hosts calling out.
pub struct Ear {
    sock: UdpSocket,
    found: Vec<(Found, Instant)>,
}
impl Ear {
    pub fn new() -> Option<Ear> {
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, CALL)).ok()?;
        sock.set_nonblocking(true).ok()?;
        Some(Ear { sock, found: Vec::new() })
    }
    pub fn found(&mut self) -> Vec<Found> {
        let mut b = [0; 64];
        while let Ok((n, from)) = self.sock.recv_from(&mut b) {
            if let Some(f) = read_call(&b[..n], from) {
                self.found.retain(|x| x.0.at != f.at);
                self.found.push((f, Instant::now()));
            }
        }
        self.found.retain(|f| f.1.elapsed() < Duration::from_secs(4));
        self.found.sort_by_key(|f| f.0.at);
        let v: Vec<Found> = self.found.iter().map(|f| f.0.clone()).collect();
        // A host on this very machine is heard twice: over the network and directly.
        let own = here();
        let twice = |f: &Found| f.at.ip().is_loopback() && v.iter().any(|o| o.at.port() == f.at.port() && Some(o.at.ip()) == own && !o.at.ip().is_loopback());
        v.iter().filter(|f| !twice(f)).cloned().collect()
    }
}
fn read_call(b: &[u8], from: SocketAddr) -> Option<Found> {
    let b = b.strip_prefix(&MAGIC[..])?;
    let (rules, b) = b.split_first_chunk::<8>()?;
    let (port, b) = b.split_first_chunk::<2>()?;
    let [people, civ, map] = *b else { return None };
    Some(Found {
        at: SocketAddr::new(from.ip(), u16::from_le_bytes(*port)), people, civ: *Civ::ALL.get(civ as usize)?, map: *MapKind::ALL.get(map as usize)?,
        foreign: u64::from_le_bytes(*rules) != RULES,
    })
}
/// This machine's address on its own network, for others to type. Nothing is sent to find out.
pub fn here() -> Option<std::net::IpAddr> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    Some(s.local_addr().ok()?.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player without a screen.
    struct Seat {
        s: Session,
        w: World,
        me: u8,
        cmds: Vec<Cmd>,
    }
    impl Seat {
        fn step(&mut self) -> bool {
            if let Some(w) = self.s.poll(&self.w) {
                self.w = w;
            }
            if self.s.paused() {
                return false;
            }
            let Some(t) = self.s.turn(&mut self.cmds, &self.w) else { return false };
            self.w.step(&t);
            self.s.after(&self.w);
            true
        }
        /// Orders of all sorts from a player who is not very good.
        fn fumble(&mut self, rng: &mut Rng) {
            let mine: Vec<Id> = self.w.units.iter().filter(|u| u.owner == self.me).map(|u| u.id).collect();
            if mine.is_empty() {
                return;
            }
            let n = self.w.map.n;
            let to = V2::tile(rng.below(n), rng.below(n));
            let units: Vec<Id> = mine.iter().copied().filter(|_| rng.below(3) == 0).collect();
            let hall = self.w.bldgs.iter().find(|b| b.owner == self.me).map(|b| b.id);
            self.cmds.push(match rng.below(6) {
                0 => Cmd::Gather { units, node: rng.below(self.w.map.nodes.len() as i32) as u32, queue: false },
                1 => Cmd::March { units, to, queue: rng.below(2) == 0 },
                2 => Cmd::Alarm,
                3 => Cmd::AllClear { building: None },
                4 if hall.is_some() => Cmd::Train { building: hall.unwrap(), kind: UnitKind::Settler },
                _ => Cmd::Move { units, to, attack: false, queue: false },
            });
        }
    }
    fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(20), "waited too long for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    /// A host and some guests around one table, and the match begun.
    fn table(guests: usize, set: impl Fn(&mut Table)) -> Vec<Seat> {
        let mut h = Host::open(Civ::Egypt, true).unwrap();
        let door = format!("127.0.0.1:{}", h.port);
        // They all want the same people, and only one can have it.
        let mut gs: Vec<Guest> = Vec::new();
        for i in 0..guests {
            gs.push(Guest::join(&door, Civ::Hatti));
            wait_for("a guest", || {
                h.wait();
                gs.iter_mut().for_each(|g| assert!(g.wait().is_none() && g.failed.is_none(), "{:?}", g.failed));
                gs[i].table.as_ref().is_some_and(|t| t.people.len() == i + 2)
            });
        }
        set(&mut h.table);
        h.wait();
        wait_for("the new terms", || {
            gs.iter_mut().for_each(|g| assert!(g.wait().is_none()));
            gs.iter().all(|g| g.table.as_ref() == Some(&h.table))
        });
        let w = h.begin(77);
        let mut all = vec![Seat { s: Session::Host(Box::new(h)), w, me: 0, cmds: vec![] }];
        for (i, mut g) in gs.into_iter().enumerate() {
            let mut w = None;
            wait_for("the world", || {
                w = g.wait();
                w.is_some()
            });
            assert_eq!(g.seat as usize, i + 1);
            all.push(Seat { me: g.seat, s: Session::Guest(Box::new(g)), w: w.unwrap(), cmds: vec![] });
        }
        all
    }
    /// Let everyone play until all have taken so many steps.
    fn play(all: &mut [Seat], to: u32, rng: &mut Rng) {
        wait_for("a match", || {
            for s in all.iter_mut() {
                if s.w.tick < to && rng.below(30) == 0 {
                    s.fumble(rng);
                }
                for _ in 0..8 {
                    if s.w.tick >= to || !s.step() {
                        break;
                    }
                }
            }
            all.iter().all(|s| s.w.tick >= to)
        });
    }

    #[test]
    fn four_play_the_same_match() {
        let mut all = table(3, |t| (t.foes, t.together, t.map) = (2, true, MapKind::Riverlands));
        let civs: Vec<Civ> = all[0].w.cfg.seats.iter().map(|s| s.civ).collect();
        assert_eq!((civs.len(), civs[0], civs[1]), (6, Civ::Egypt, Civ::Hatti));
        assert!((1..6).all(|i| !civs[..i].contains(&civs[i])), "every people once: {civs:?}");
        assert!(all[0].w.friends(1, 3) && all[0].w.foes(0, 4));
        let mut rng = Rng(5);
        play(&mut all, 2 * NOTES + 40, &mut rng);
        let h = all[0].w.hash();
        assert!(all.iter().all(|s| s.w.hash() == h), "worlds drifted apart");
        assert!(all.iter_mut().all(|s| s.s.news().is_empty()));
        // Any of them can stop the clock, and start it again.
        all[2].s.pause(true);
        wait_for("the pause", || {
            all.iter_mut().for_each(|s| { s.step(); });
            all.iter().all(|s| s.s.paused())
        });
        all[0].s.pause(false);
        // One world goes wrong: it is noticed and put right.
        all[1].w.players[1].stock[0] += 500;
        play(&mut all, 5 * NOTES, &mut rng);
        assert_eq!(all[1].s.news(), [News::Mended]);
        let h = all[0].w.hash();
        assert!(all.iter().all(|s| s.w.hash() == h), "still apart after mending");
        // One leaves in the middle: a computer king steps in, for everybody alike.
        let gone = all.remove(3);
        assert_eq!(gone.me, 3);
        drop(gone);
        wait_for("the regent", || {
            all.iter_mut().for_each(|s| { s.step(); });
            all.iter().all(|s| s.w.ais[3].is_some())
        });
        assert_eq!(all[0].s.news(), [News::Left(3)]);
        let to = all[0].w.tick + 300;
        play(&mut all, to, &mut rng);
        let h = all[0].w.hash();
        assert!(all.iter().all(|s| s.w.hash() == h));
        // The host leaves: the others can go on by themselves.
        all.remove(0);
        wait_for("the end", || {
            all.iter_mut().for_each(|s| { s.step(); });
            all.iter().all(|s| s.s.over())
        });
        let s = &mut all[0];
        alone(&mut s.w, s.me);
        assert!((0..6).all(|p| s.w.ais[p].is_none() == (p == s.me as usize)));
    }

    #[test]
    fn the_host_waits_for_the_slow_but_not_for_ever() {
        let mut all = table(1, |t| t.foes = 1);
        let mut n = 0;
        while all[0].step() {
            n += 1;
        }
        assert_eq!(n, LAG + 1, "the host runs ahead only so far");
        assert!(!all[0].step());
        wait_for("the guest", || {
            all[1].step();
            all[1].w.tick >= LAG
        });
        wait_for("the host", || all[0].step());
    }

    #[test]
    fn words_reach_those_they_are_meant_for() {
        let mut all = table(3, |t| t.foes = 0);
        for s in &mut all {
            // Two of them are friends.
            s.w.ally(1, 2);
        }
        let mut heard: Vec<Vec<News>> = vec![Vec::new(); 4];
        let mut hear = |all: &mut Vec<Seat>, what: &str, n: [usize; 4]| {
            wait_for(what, || {
                for (s, h) in all.iter_mut().zip(&mut heard) {
                    let _ = s.s.poll(&s.w);
                    h.extend(s.s.news());
                }
                heard.iter().map(|h| h.len()).eq(n)
            });
            // Nothing more comes after it.
            std::thread::sleep(Duration::from_millis(60));
            for (s, h) in all.iter_mut().zip(&mut heard) {
                let _ = s.s.poll(&s.w);
                h.extend(s.s.news());
            }
            assert!(heard.iter().map(|h| h.len()).eq(n), "{what}: {heard:?}");
            std::mem::replace(&mut heard, vec![Vec::new(); 4])
        };
        let text = |t: &str| Word::Text(t.into());
        let me: Vec<u8> = all.iter().map(|s| s.me).collect();
        assert_eq!(me, [0, 1, 2, 3]);
        let seat = &mut all[1];
        seat.s.speak(&seat.w, text(" to\x07 all "), true);
        assert_eq!(hear(&mut all, "a word to all", [1, 0, 1, 1])[3], [News::Word(1, text("to all"), true)]);
        let seat = &mut all[1];
        seat.s.speak(&seat.w, Word::Look(V2::tile(9, 9)), false);
        assert_eq!(hear(&mut all, "a sign to a friend", [0, 0, 1, 0])[2], [News::Word(1, Word::Look(V2::tile(9, 9)), false)]);
        // Neither empty words, nor places off the map, nor a speech.
        let seat = &mut all[0];
        for w in [text("  "), text("\u{4e00}"), Word::Look(V2::tile(-4, 900)), Word::Text("ha".repeat(4000))] {
            seat.s.speak(&seat.w, w, true);
        }
        let got = hear(&mut all, "a long word", [0, 1, 1, 1]);
        assert!(matches!(&got[3][0], News::Word(0, Word::Text(t), true) if t.len() == BREATH));
        // Someone who will not stop is not passed on for ever.
        let seat = &mut all[3];
        for _ in 0..500 {
            seat.s.speak(&seat.w, text("me!"), true);
        }
        let n = CHATTER as usize;
        hear(&mut all, "enough of it", [n, n, n, 0]);
    }

    #[test]
    fn strangers_and_rubbish_are_turned_away() {
        let mut h = Host::open(Civ::Crete, true).unwrap();
        let at = (Ipv4Addr::LOCALHOST, h.port);
        // Noise, a message too long, and a different version.
        let mut a = TcpStream::connect(at).unwrap();
        a.write_all(&[255; 64]).unwrap();
        let mut b = TcpStream::connect(at).unwrap();
        b.write_all(&Link::pack(&Say::Hello { rules: 1, civ: Civ::Egypt })).unwrap();
        let mut c = TcpStream::connect(at).unwrap();
        c.write_all(&[5, 0, 0, 0, 9, 9, 9, 9, 9]).unwrap();
        let mut told = false;
        wait_for("them to be shown out", || {
            h.wait();
            let mut buf = [0; 64];
            b.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
            told |= matches!(b.read(&mut buf), Ok(n) if n > 0);
            told && h.peers.is_empty()
        });
        assert_eq!(h.table.people, [Civ::Crete]);
        // Nobody sits at a full table.
        h.table.foes = 0;
        let door = format!("127.0.0.1:{}", h.port);
        let mut gs: Vec<Guest> = (0..6).map(|_| Guest::join(&door, Civ::Egypt)).collect();
        wait_for("a full table", || {
            h.wait();
            gs.iter_mut().for_each(|g| { g.wait(); });
            gs.iter().filter(|g| g.table.is_some()).count() == 5 && gs.iter().any(|g| g.failed.is_some())
        });
        assert_eq!(h.table.people.len(), 6);
        assert!(gs.iter().any(|g| g.failed.as_deref() == Some("That table is full")));
        // Someone gets up, and the others move along.
        let i = gs.iter().position(|g| g.seat == 2 && g.failed.is_none()).unwrap();
        gs.remove(i);
        wait_for("a free seat", || {
            h.wait();
            gs.iter_mut().for_each(|g| { g.wait(); });
            gs.iter().filter_map(|g| g.table.as_ref()).all(|t| t.people.len() == 5)
        });
        let mut seats: Vec<u8> = gs.iter().filter(|g| g.failed.is_none()).map(|g| g.seat).collect();
        seats.sort();
        assert_eq!(seats, [1, 2, 3, 4]);
        // Nobody at home.
        let mut g = Guest::join("127.0.0.1:1", Civ::Egypt);
        wait_for("an answer", || {
            g.wait();
            g.failed.is_some()
        });
        assert_eq!(g.failed.as_deref(), Some("Nobody is hosting a game at 127.0.0.1:1"));
        // Whoever listens hears the table called out, if no other game on this machine is listening.
        if let Some(mut ear) = Ear::new() {
            h.table.foes = 0;
            let mut mine = None;
            wait_for("the call", || {
                h.wait();
                mine = ear.found().into_iter().find(|f| f.at.port() == h.port);
                mine.as_ref().is_some_and(|f| f.people == 5)
            });
            let f = mine.unwrap();
            assert_eq!((f.civ, f.map, f.foreign), (Civ::Crete, MapKind::Riverlands, false));
        }
        // A host who talks nonsense: whatever a guest makes of it, it goes on running.
        let mut r = Rng(11);
        let table = Say::Table { table: h.table.clone(), seat: 1 };
        let real: Vec<Arc<[u8]>> = [table, Say::Begin { seat: 1, world: Table::new(Civ::Egypt).world(3).save() }, Say::Pace { paused: false, speed: f32::NAN }, Say::Turn(vec![(9, Cmd::Alarm)])].iter().map(Link::pack).collect();
        for k in 0..40 {
            let liar = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let mut g = Guest::join(&format!("127.0.0.1:{}", liar.local_addr().unwrap().port()), Civ::Egypt);
            let (mut s, _) = liar.accept().unwrap();
            let mut lies = Vec::new();
            for _ in 0..4 {
                let mut b = real[r.below(4) as usize].to_vec();
                for _ in 0..k % 4 {
                    let at = r.range(4, b.len() as i32 - 1) as usize;
                    b[at] = r.below(256) as u8;
                }
                lies.extend(b);
            }
            // Told while the guest listens: a Mac does not take in this much ahead of time.
            let tale = std::thread::spawn(move || {
                let _ = s.write_all(&lies);
                let _ = s.shutdown(Shutdown::Write);
                s
            });
            wait_for("the end of it", || {
                g.wait();
                g.failed.is_some() || g.begun.is_some()
            });
            tale.join().unwrap();
            assert!(g.speed.is_finite() && g.table.is_none_or(|t| t.people.len() <= MAX_PLAYERS));
        }
        // Calls that are not calls.
        let from = SocketAddr::from((Ipv4Addr::LOCALHOST, 9));
        assert!(read_call(b"CLAYCRWN", from).is_none() && read_call(&[0; 21], from).is_none());
    }
}
