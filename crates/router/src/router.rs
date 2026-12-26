use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sf_protocol::control::{self, LobbyEntry, Op, Request};

use crate::diag::DiagLimiter;

const REAP_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub flows: usize,
    pub flows_per_ip: usize,
    pub bindings: usize,
    /// Longer than a lobby's own 30 s timeout, so a flow never ends under a player the lobby still has.
    pub flow_idle: Duration,
    /// Longer than `flow_idle`, so a pause between a reaped flow and the next SELECT keeps the lobby choice.
    pub binding_idle: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            flows: 4096,
            flows_per_ip: 64,
            bindings: 8192,
            flow_idle: Duration::from_secs(45),
            binding_idle: Duration::from_secs(5 * 60),
        }
    }
}

pub trait Lobbies {
    fn list(&self) -> Vec<LobbyEntry>;

    fn get(&self, code: &str) -> Option<LobbyEntry> {
        self.list().into_iter().find(|lobby| lobby.code == code)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Drop,
    Forward { code: Arc<str> },
    Reply(Vec<u8>),
    Create { nonce: u32 },
    Restart { code: String, nonce: u32 },
    Report { code: String, text: String },
}

struct Flow {
    code: Arc<str>,
    last_seen: Instant,
}

struct Binding {
    code: Arc<str>,
    last_seen: Instant,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub flows: usize,
    pub by_code: BTreeMap<Arc<str>, usize>,
}

pub struct Router {
    limits: Limits,
    default_code: Option<Arc<str>>,
    flows: HashMap<SocketAddr, Flow>,
    by_endpoint: HashMap<SocketAddr, Binding>,
    by_ip: HashMap<IpAddr, Binding>,
    diag: DiagLimiter,
    next_reap: Option<Instant>,
}

impl Router {
    pub fn new(limits: Limits, default_code: Option<&str>) -> Self {
        Self {
            limits,
            default_code: default_code.map(Arc::from),
            flows: HashMap::new(),
            by_endpoint: HashMap::new(),
            by_ip: HashMap::new(),
            diag: DiagLimiter::default(),
            next_reap: None,
        }
    }

    pub fn handle(&mut self, now: Instant, from: SocketAddr, datagram: &[u8], lobbies: &impl Lobbies) -> Action {
        self.reap(now, lobbies);
        if control::is_control(datagram) {
            return Request::parse(datagram).map_or(Action::Drop, |request| self.control(now, from, &request, lobbies));
        }
        self.forward(now, from, lobbies)
    }

    pub fn note_reply(&mut self, now: Instant, to: SocketAddr) {
        if let Some(flow) = self.flows.get_mut(&to) {
            flow.last_seen = now;
        }
    }

    pub fn stats(&self) -> Stats {
        let mut by_code = BTreeMap::new();
        for flow in self.flows.values() {
            *by_code.entry(flow.code.clone()).or_default() += 1;
        }
        Stats { flows: self.flows.len(), by_code }
    }

    fn forward(&mut self, now: Instant, from: SocketAddr, lobbies: &impl Lobbies) -> Action {
        if let Some(flow) = self.flows.get_mut(&from) {
            flow.last_seen = now;
            return Action::Forward { code: flow.code.clone() };
        }
        let Some(code) = self.lobby_for(now, from, lobbies) else { return Action::Drop };
        if self.flows.len() >= self.limits.flows || self.flows_from(from.ip()) >= self.limits.flows_per_ip {
            return Action::Drop;
        }
        self.flows.insert(from, Flow { code: code.clone(), last_seen: now });
        Action::Forward { code }
    }

    fn lobby_for(&mut self, now: Instant, from: SocketAddr, lobbies: &impl Lobbies) -> Option<Arc<str>> {
        let binding = match self.by_endpoint.get_mut(&from) {
            Some(binding) => Some(binding),
            None => self.by_ip.get_mut(&from.ip()),
        };
        let code = match binding {
            Some(binding) => {
                lobbies.get(&binding.code)?;
                binding.last_seen = now;
                binding.code.clone()
            }
            None => self.default_code.clone().filter(|code| lobbies.get(code).is_some())?,
        };
        Some(code)
    }

    fn flows_from(&self, ip: IpAddr) -> usize {
        self.flows.keys().filter(|client| client.ip() == ip).count()
    }

    fn control(&mut self, now: Instant, from: SocketAddr, request: &Request, lobbies: &impl Lobbies) -> Action {
        let nonce = request.nonce;
        match request.op {
            Op::Select => self.select(now, from, request, lobbies),
            Op::Bind => self.bind(now, from, &request.code, lobbies),
            Op::Leave => {
                self.by_endpoint.remove(&from);
                self.by_ip.remove(&from.ip());
                self.drop_stale_flows(now, Some(from.ip()), lobbies);
                Action::Reply(control::select_ack(nonce, true))
            }
            Op::List => {
                let mut entries = lobbies.list();
                entries.sort_by(|a, b| a.code.cmp(&b.code));
                Action::Reply(control::list_reply(nonce, &entries))
            }
            Op::Create => Action::Create { nonce },
            Op::Restart => match lobbies.get(&request.code) {
                Some(lobby) if lobby.players == 0 => Action::Restart { code: lobby.code, nonce },
                _ => Action::Reply(control::control_ack(nonce, false)),
            },
            Op::Diag => {
                let text = request.diag_text();
                if text.is_empty() || !self.diag.allow(now, from.ip()) {
                    return Action::Drop;
                }
                Action::Report { code: request.code.clone(), text }
            }
        }
    }

    fn select(&mut self, now: Instant, from: SocketAddr, request: &Request, lobbies: &impl Lobbies) -> Action {
        if lobbies.get(&request.code).is_none() {
            return Action::Reply(control::select_ack(request.nonce, false));
        }
        if !self.has_room_for_binding(from) {
            return Action::Drop;
        }
        let binding = || Binding { code: Arc::from(request.code.as_str()), last_seen: now };
        self.by_endpoint.insert(from, binding());
        self.by_ip.insert(from.ip(), binding());
        self.drop_stale_flows(now, Some(from.ip()), lobbies);
        Action::Reply(control::select_ack(request.nonce, true))
    }

    /// Never answered: the game socket sends this, and a reply would land in the game's own receive queue. The per-IP
    /// binding stays as it is, so another player behind the same address isn't moved.
    fn bind(&mut self, now: Instant, from: SocketAddr, code: &str, lobbies: &impl Lobbies) -> Action {
        if lobbies.get(code).is_some() && self.has_room_for_binding(from) {
            self.by_endpoint.insert(from, Binding { code: Arc::from(code), last_seen: now });
            if self.flows.get(&from).is_some_and(|flow| *flow.code != *code) {
                self.flows.remove(&from);
            }
        }
        Action::Drop
    }

    fn has_room_for_binding(&self, from: SocketAddr) -> bool {
        self.by_endpoint.contains_key(&from) || self.by_endpoint.len() < self.limits.bindings
    }

    fn drop_stale_flows(&mut self, now: Instant, only: Option<IpAddr>, lobbies: &impl Lobbies) {
        let clients: Vec<_> =
            self.flows.keys().copied().filter(|client| only.is_none_or(|ip| client.ip() == ip)).collect();
        for client in clients {
            let current = self.lobby_for(now, client, lobbies);
            if current.as_ref() != self.flows.get(&client).map(|flow| &flow.code) {
                self.flows.remove(&client);
            }
        }
    }

    fn reap(&mut self, now: Instant, lobbies: &impl Lobbies) {
        if self.next_reap.is_some_and(|at| now < at) {
            return;
        }
        self.next_reap = Some(now + REAP_INTERVAL);
        let Limits { flow_idle, binding_idle, .. } = self.limits;
        self.flows.retain(|_, flow| now.duration_since(flow.last_seen) <= flow_idle);
        self.drop_stale_flows(now, None, lobbies);
        self.by_endpoint.retain(|_, binding| now.duration_since(binding.last_seen) <= binding_idle);
        self.by_ip.retain(|_, binding| now.duration_since(binding.last_seen) <= binding_idle);
    }
}
