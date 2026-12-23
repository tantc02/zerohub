//! Answers requests: keeps the list of networks and hands work to the task of each.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use ipnet::IpNet;
use tokio::sync::{Mutex, Notify, mpsc, oneshot};
use zerohub_core::arbiter::shared;
use zerohub_core::model::{
    Choice, Clash, ExitChoice, Fault, Hue, Network, NextNetwork, Options, Overview, Provider, Request, Response, SYSTEM_ID, ServiceState,
    State,
    NetworkView, validate_management_url, validate_name,
};
use zerohub_core::provider::{Binary, Endpoint, Mode, Paths, engine};

use crate::board::Board;
use crate::clients::Clients;
use crate::hostdns;
use crate::store::{Store, new_id};
use crate::system::{self, Installed};
use crate::task::{self, Order};

/// How many shared ranges are listed. More of them do not help anyone.
pub const SHOWN: usize = 5;
/// Between two saves of what the networks themselves cause.
const SAVE_PAUSE: Duration = Duration::from_secs(2);

const OFF: &str = "NetBird is turned off. Choose one in Services first.";

pub struct Config {
    pub paths: Paths,
    pub clients: Clients,
    pub mode: Mode,
    pub hostname: String,
    /// Where the client answers that the user installed.
    pub installed: Option<Endpoint>,
}

pub struct Shared {
    pub cfg: Config,
    pub installed: Option<Installed>,
    board: StdMutex<Board>,
    /// The board has something the manager should save.
    pub changed: Notify,
}

impl Shared {
    /// Never held across an await.
    pub fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn choice(&self, provider: Provider) -> Choice {
        let chosen = self.board().preferences.choices.get(&provider).copied();
        chosen.unwrap_or_else(|| self.cfg.clients.default_choice())
    }

    /// The program for a network of this kind. Can take a moment.
    pub fn binary(&self, provider: Provider) -> Result<Binary> {
        self.cfg.clients.binary(self.choice(provider))
    }

    fn capacity(&self, provider: Provider) -> u32 {
        engine(provider).capacity(self.choice(provider))
    }
}

struct Inner {
    store: Store,
    tasks: HashMap<String, mpsc::Sender<Order>>,
}

pub struct Manager {
    shared: Arc<Shared>,
    /// Held while the list changes, not while a network connects.
    inner: Mutex<Inner>,
    /// Held while networks move to another client, and while the list changes.
    switching: Mutex<()>,
}

fn addresses(board: &Board, networks: &[Network], id: &str) -> Option<BTreeSet<IpNet>> {
    let reach = board.reaches.get(id)?;
    if id == SYSTEM_ID {
        return Some(reach.addresses(&BTreeSet::new()));
    }
    let net = networks.iter().find(|n| n.id == id)?;
    Some(if net.options.accept_routes { reach.addresses(&net.disabled_routes) } else { [reach.overlay].into() })
}

/// Those of `among` that share addresses with this network. Empty while its addresses are not known.
fn rivals(board: &Board, networks: &[Network], id: &str, among: &[String]) -> Vec<(String, BTreeSet<IpNet>)> {
    let Some(mine) = addresses(board, networks, id) else { return vec![] };
    let common = |other: &String| Some((other.clone(), shared(&mine, &addresses(board, networks, other)?)));
    among.iter().filter(|o| *o != id).filter_map(common).filter(|(_, ranges)| !ranges.is_empty()).collect()
}

/// The networks that are on.
fn on(board: &Board) -> Vec<String> {
    board.views.values().filter(|v| holds(v)).map(|v| v.id.clone()).collect()
}

/// A network that failed is tried again, so it keeps its addresses. One that waits for a sign-in does not.
fn holds(view: &NetworkView) -> bool {
    view.wanted && view.state != State::NeedsLogin
}

fn clashes(board: &Board, networks: &[Network]) -> Vec<Clash> {
    let installed = board.views.contains_key(SYSTEM_ID).then(|| SYSTEM_ID.to_owned());
    let all: Vec<String> = installed.into_iter().chain(networks.iter().map(|n| n.id.clone())).collect();
    let mut out = vec![];
    for (i, id) in all.iter().enumerate() {
        for (other, ranges) in rivals(board, networks, id, &all[i + 1..]) {
            out.push(Clash { networks: [id.clone(), other], ranges: first(ranges) });
        }
    }
    out
}

/// Tells the user that "Connect all" left a network out.
fn skip(board: &mut Board, id: &str, rivals: Vec<(String, BTreeSet<IpNet>)>) {
    let ranges: BTreeSet<IpNet> = rivals.iter().flat_map(|(_, r)| r.iter().copied()).collect();
    let ranges: Vec<_> = first(ranges).iter().map(ToString::to_string).collect();
    board.keep_off(id, rivals.into_iter().map(|(id, _)| id).collect(), &ranges, None);
}

fn first(ranges: impl IntoIterator<Item = IpNet>) -> Vec<IpNet> {
    ranges.into_iter().take(SHOWN).collect()
}

impl Manager {
    pub async fn start(cfg: Config) -> Result<Arc<Self>> {
        let mut store = Store::open(&cfg.paths.state)?;
        let tunnel = cfg.mode == Mode::Tunnel;
        if tunnel {
            hostdns::clear_all()?;
        }
        let networks = &store.data.networks;
        let reaches = networks.iter().filter_map(|n| Some((n.id.clone(), n.reach.clone()?))).collect();
        let board = Board { preferences: store.data.preferences.clone(), reaches, ..Default::default() };
        let installed = cfg.installed.clone().map(Installed::new);
        let shared = Arc::new(Shared { cfg, installed, board: StdMutex::new(board), changed: Notify::new() });
        // Before any network connects, so that the installed client comes first.
        system::start(shared.clone()).await;
        let mut on = on(&shared.board());
        for net in networks.iter().filter(|n| n.enabled && n.options.auto_connect) {
            if rivals(&shared.board(), networks, &net.id, &on).is_empty() {
                on.push(net.id.clone());
            }
        }
        // Two with the same addresses were both saved as on by an older version, or got new routes since.
        store.data.networks.iter_mut().filter(|n| n.options.auto_connect).for_each(|n| n.enabled &= on.contains(&n.id));
        let mut tasks = HashMap::new();
        for net in &store.data.networks {
            let wanted = on.contains(&net.id);
            tasks.insert(net.id.clone(), task::spawn(shared.clone(), net.clone(), wanted));
        }
        let manager = Arc::new(Self { shared, inner: Mutex::new(Inner { store, tasks }), switching: Mutex::default() });
        let this = manager.clone();
        tokio::spawn(async move {
            loop {
                this.shared.changed.notified().await;
                if let Err(e) = this.keep().await {
                    eprintln!("save the networks: {e:#}");
                }
                tokio::time::sleep(SAVE_PAUSE).await;
            }
        });
        Ok(manager)
    }

    /// Saves what the networks found out on their own.
    async fn keep(&self) -> Result<()> {
        let mut inner = self.inner.lock().await;
        let mut dirty = false;
        {
            let mut board = self.shared.board();
            let turned_off = std::mem::take(&mut board.turned_off);
            for net in &mut inner.store.data.networks {
                let reach = board.reaches.get(&net.id);
                let enabled = net.enabled && !turned_off.contains(&net.id);
                if net.reach.as_ref() != reach || net.enabled != enabled {
                    (net.reach, net.enabled) = (reach.cloned(), enabled);
                    dirty = true;
                }
            }
        }
        if dirty { inner.store.save() } else { Ok(()) }
    }

    pub async fn handle(&self, request: Request) -> Response {
        self.dispatch(request).await.unwrap_or_else(|e| Response::Error { problem: Fault::problem_of(&e), message: format!("{e:#}") })
    }

    async fn dispatch(&self, request: Request) -> Result<Response> {
        match request {
            Request::Overview => {
                return Ok(Response::Overview { overview: Box::new(self.overview().await) });
            }
            Request::Add { provider, name, management_url, hue } => {
                let id = self.add(provider, &name, &management_url, hue).await?;
                return self.view(&id);
            }
            Request::Connect { id, setup_key, switch } if id == SYSTEM_ID => {
                ensure!(setup_key.is_none(), "Sign in with the NetBird app.");
                self.make_room(&id, &switch).await?;
                system::turn(&self.shared, true).await?;
                return self.view(&id);
            }
            Request::Disconnect { id } if id == SYSTEM_ID => {
                system::turn(&self.shared, false).await?;
                return self.view(&id);
            }
            Request::Connect { id, setup_key, switch } => {
                let provider = self.inner.lock().await.store.get(&id)?.provider;
                ensure!(self.shared.choice(provider) != Choice::Off, OFF);
                self.make_room(&id, &switch).await?;
                self.set_enabled(&id, true).await?;
                self.order(&id, |reply| Order::Connect { setup_key, reply }).await?;
                return self.view(&id);
            }
            Request::Disconnect { id } => {
                self.set_enabled(&id, false).await?;
                self.order(&id, |reply| Order::Disconnect { reply }).await?;
                return self.view(&id);
            }
            Request::Remove { id } => self.remove(&id).await?,
            Request::Rename { id, name } => self.rename(&id, &name).await?,
            Request::ConnectAll { auto_only } => self.connect_all(auto_only).await?,
            Request::DisconnectAll { installed } => {
                self.shared.board().kept_off.clear();
                self.turn_off(|_| true).await?;
                if installed && self.shared.board().views.contains_key(SYSTEM_ID) {
                    system::turn(&self.shared, false).await?;
                }
            }
            Request::SetOptions { id, options } => self.set_options(&id, options).await?,
            Request::SetRoute { id, route, enabled } => self.set_route(&id, route, enabled).await?,
            Request::SetExit { exit } => self.set_exit(exit).await?,
            Request::Dismiss { networks } => self.shared.board().kept_off.retain(|k| !networks.contains(&k.network)),
            Request::Use { provider, choice } => self.use_client(provider, choice).await?,
        }
        Ok(Response::Done)
    }

    fn view(&self, id: &str) -> Result<Response> {
        let view = self.shared.board().views.get(id).context("no such network")?.clone();
        Ok(Response::Network { network: Box::new(view) })
    }

    async fn overview(&self) -> Overview {
        let inner = self.inner.lock().await;
        let next = self.next(&inner.store, Provider::default());
        let provider = Provider::Netbird;
        let choice = self.shared.choice(provider);
        let version = self.shared.cfg.clients.version(choice);
        let services = vec![ServiceState { provider, choice, version, capacity: self.shared.capacity(provider) }];
        let board = self.shared.board();
        // In the order they were added, after the one that was there before ZeroHub.
        let managed = inner.store.data.networks.iter().filter_map(|n| board.views.get(&n.id));
        Overview {
            helper_version: env!("CARGO_PKG_VERSION").into(),
            services,
            networks: board.views.get(SYSTEM_ID).into_iter().chain(managed).cloned().collect(),
            clashes: clashes(&board, &inner.store.data.networks),
            kept_off: board.kept_off.clone(),
            exit: board.preferences.exit.clone(),
            events: board.events.iter().cloned().collect(),
            next,
        }
    }

    fn next(&self, store: &Store, provider: Provider) -> Option<NextNetwork> {
        let engine = engine(provider);
        let slot = store.free_slot(self.shared.capacity(provider))?;
        Some(NextNetwork { interface: engine.interface_name(slot), wg_port: store.free_port()? })
    }

    async fn add(&self, provider: Provider, name: &str, url: &str, hue: Option<Hue>) -> Result<String> {
        validate_name(name)?;
        let management_url = validate_management_url(url)?;
        let _only = self.switching.lock().await;
        let mut inner = self.inner.lock().await;
        let Some(slot) = inner.store.free_slot(self.shared.capacity(provider)) else {
            bail!(self.full(provider));
        };
        let used: Vec<Hue> = inner.store.data.networks.iter().map(|n| n.hue).collect();
        let net = Network {
            id: new_id(),
            provider,
            name: name.trim().to_owned(),
            management_url,
            hue: hue.unwrap_or_else(|| Hue::next(&used)),
            slot,
            wg_port: inner.store.free_port().context("no free UDP port")?,
            options: Options::default(),
            disabled_routes: Default::default(),
            enabled: false,
            reach: None,
        };
        inner.store.data.networks.push(net.clone());
        if let Err(e) = inner.store.save() {
            inner.store.data.networks.pop();
            return Err(e);
        }
        let id = net.id.clone();
        inner.tasks.insert(id.clone(), task::spawn(self.shared.clone(), net, false));
        Ok(id)
    }

    async fn remove(&self, id: &str) -> Result<()> {
        let _only = self.switching.lock().await;
        let task = {
            let mut inner = self.inner.lock().await;
            inner.store.get(id)?;
            inner.tasks.remove(id).context("the network is being removed")?
        };
        // Its server may take a while to answer. The other networks do not wait for that.
        let (tx, rx) = oneshot::channel();
        if task.send(Order::Stop { forget: true, reply: tx }).await.is_ok() {
            let _ = rx.await;
        }
        let mut inner = self.inner.lock().await;
        // `get` found the id in our own list, so this stays inside the state directory.
        let dir = self.shared.cfg.paths.state.join(id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).with_context(|| format!("remove {}", dir.display()))?;
        }
        let data = &mut inner.store.data;
        data.networks.retain(|n| n.id != id);
        if data.preferences.exit.as_ref().is_some_and(|e| e.network == id) {
            data.preferences.exit = None;
        }
        inner.store.save()?;
        let mut board = self.shared.board();
        board.preferences = inner.store.data.preferences.clone();
        board.views.remove(id);
        board.events.retain(|e| e.network != id);
        board.reaches.remove(id);
        board.turned_off.remove(id);
        for kept in &mut board.kept_off {
            kept.by.retain(|other| other != id);
        }
        board.kept_off.retain(|k| k.network != id && !k.by.is_empty());
        Ok(())
    }

    async fn rename(&self, id: &str, name: &str) -> Result<()> {
        validate_name(name)?;
        let name = name.trim().to_owned();
        self.update(id, |net| net.name.clone_from(&name)).await?;
        // The task follows in its own time; whoever asked sees the new name right away.
        if let Some(view) = self.shared.board().views.get_mut(id) {
            view.name = name;
        }
        Ok(())
    }

    async fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        let mut inner = self.inner.lock().await;
        // The user decided anew.
        self.shared.board().turned_off.remove(id);
        let net = inner.store.get(id)?;
        if net.enabled != enabled {
            net.enabled = enabled;
            inner.store.save()?;
        }
        Ok(())
    }

    /// Turns off the networks that are in the way of this one, if the user agreed to every one.
    async fn make_room(&self, id: &str, agreed: &[String]) -> Result<()> {
        let rivals: Vec<String> = {
            let inner = self.inner.lock().await;
            let networks = &inner.store.data.networks;
            let mut board = self.shared.board();
            // Whether a sign-in succeeds is open, so nothing is turned off for it yet.
            if board.views.get(id).is_some_and(|v| holds(v) || v.state == State::NeedsLogin) {
                board.kept_off.clear();
                return Ok(());
            }
            let rivals: Vec<String> = rivals(&board, networks, id, &on(&board)).into_iter().map(|(id, _)| id).collect();
            if !rivals.iter().all(|r| agreed.contains(r)) {
                let verb = if rivals.len() == 1 { "is" } else { "are" };
                bail!(
                    "{} uses the same addresses as {}, which {verb} on. They can’t be on together.",
                    board.names(&[id.to_owned()]),
                    board.names(&rivals)
                );
            }
            // The new decision makes old news pointless.
            board.kept_off.clear();
            rivals
        };
        // First, because it is the one that can refuse.
        if rivals.iter().any(|r| r == SYSTEM_ID) {
            system::turn(&self.shared, false).await?;
        }
        self.turn_off(|n| rivals.contains(&n.id)).await
    }

    /// Sends an order to a network and waits until it was carried out.
    async fn order(&self, id: &str, make: impl FnOnce(oneshot::Sender<Result<()>>) -> Order) -> Result<()> {
        let task = self.inner.lock().await.tasks.get(id).context("no such network")?.clone();
        let (tx, rx) = oneshot::channel();
        task.send(make(tx)).await.map_err(|_| anyhow!("the network was removed"))?;
        rx.await.context("the network was removed")?
    }

    async fn connect_all(&self, auto_only: bool) -> Result<()> {
        let mut inner = self.inner.lock().await;
        let mut ids = vec![];
        let mut installed = false;
        let shared = &self.shared;
        let paths = &self.shared.cfg.paths;
        // Asked now, because it needs the board, which is locked below.
        let usable = |n: &Network| shared.choice(n.provider) != Choice::Off;
        let usable: Vec<String> = inner.store.data.networks.iter().filter(|n| usable(n)).map(|n| n.id.clone()).collect();
        let starts = |n: &Network| {
            usable.contains(&n.id)
                && (!auto_only || (n.options.auto_connect && paths.signed_in(&n.id).exists()))
        };
        {
            let mut board = shared.board();
            if !auto_only {
                board.kept_off.clear();
            }
            let mut on = on(&board);
            let networks = inner.store.data.networks.clone();
            // The installed client decides on its own what happens at login.
            if !auto_only && board.views.get(SYSTEM_ID).is_some_and(|v| matches!(v.state, State::Off | State::Error)) {
                let rivals = rivals(&board, &networks, SYSTEM_ID, &on);
                if rivals.is_empty() {
                    installed = true;
                    on.push(SYSTEM_ID.into());
                } else {
                    skip(&mut board, SYSTEM_ID, rivals);
                }
            }
            // Earlier in the list wins, and the user hears about the others.
            for net in inner.store.data.networks.iter_mut().filter(|n| starts(n)) {
                if !on.contains(&net.id) {
                    let rivals = rivals(&board, &networks, &net.id, &on);
                    if !rivals.is_empty() {
                        net.enabled = false;
                        // At login nobody asked for all of them; the list says it anyway.
                        if !auto_only {
                            skip(&mut board, &net.id, rivals);
                        }
                        continue;
                    }
                    if board.views.get(&net.id).is_none_or(|v| v.state != State::NeedsLogin) {
                        on.push(net.id.clone());
                    }
                }
                board.turned_off.remove(&net.id);
                net.enabled = true;
                ids.push(net.id.clone());
            }
        }
        inner.store.save()?;
        for id in ids {
            // A network that is on, or waits for the user, is left alone.
            let state = self.shared.board().views.get(&id).map(|v| v.state);
            if matches!(state, Some(State::Off | State::Error))
                && let Some(task) = inner.tasks.get(&id)
            {
                task.send(Order::Start).await.ok();
            }
        }
        drop(inner);
        if installed {
            system::turn(&self.shared, true).await?;
        }
        Ok(())
    }

    /// Disconnects these networks at the same time, and waits for it.
    async fn turn_off(&self, which: impl Fn(&Network) -> bool) -> Result<()> {
        let mut inner = self.inner.lock().await;
        let Inner { store, tasks } = &mut *inner;
        let mut waits = vec![];
        for net in store.data.networks.iter_mut().filter(|n| which(n)) {
            net.enabled = false;
            let (reply, rx) = oneshot::channel();
            if let Some(task) = tasks.get(&net.id)
                && task.send(Order::Disconnect { reply }).await.is_ok()
            {
                waits.push(rx);
            }
        }
        if !waits.is_empty() {
            store.save()?;
        }
        drop(inner);
        for rx in waits {
            let _ = rx.await;
        }
        Ok(())
    }

    async fn update(&self, id: &str, change: impl FnOnce(&mut Network)) -> Result<()> {
        let mut inner = self.inner.lock().await;
        let net = inner.store.get(id)?;
        change(net);
        let net = net.clone();
        inner.store.save()?;
        let task = inner.tasks.get(id).context("the network is being removed")?.clone();
        drop(inner);
        task.send(Order::Update(Box::new(net))).await.map_err(|_| anyhow!("the network was removed"))
    }

    async fn set_options(&self, id: &str, options: Options) -> Result<()> {
        self.update(id, |net| net.options = options).await
    }

    async fn set_route(&self, id: &str, route: String, enabled: bool) -> Result<()> {
        ensure!(route.len() <= 256, "invalid route");
        self.update(id, |net| {
            if enabled {
                net.disabled_routes.remove(&route);
            } else if net.disabled_routes.len() < 10_000 {
                net.disabled_routes.insert(route);
            }
        })
        .await
    }

    async fn set_exit(&self, exit: Option<ExitChoice>) -> Result<()> {
        if let Some(choice) = &exit {
            let board = self.shared.board();
            let view = board.views.get(&choice.network).filter(|v| v.managed).context("no such network")?;
            ensure!(view.routes.iter().any(|r| r.id == choice.route && r.is_exit()), "no such exit node");
        }
        self.set_preferences(|p| p.exit = exit).await
    }

    fn full(&self, provider: Provider) -> String {
        match (self.shared.choice(provider), self.shared.capacity(provider)) {
            (Choice::Off, _) => OFF.into(),
            (Choice::Installed, n) => {
                format!("Your own NetBird can run {n} networks in ZeroHub. For more, choose the copy managed by ZeroHub in Services.")
            }
            (Choice::Managed, n) => format!("At most {n} networks can run at once."),
        }
    }

    async fn use_client(&self, provider: Provider, choice: Choice) -> Result<()> {
        let _only = self.switching.lock().await;
        let before = self.shared.choice(provider);
        // Nothing changes unless the new one is in place.
        if choice != Choice::Off {
            let shared = self.shared.clone();
            tokio::task::spawn_blocking(move || shared.cfg.clients.binary(choice)).await??;
        }
        let capacity = engine(provider).capacity(choice);
        let mut moving = vec![];
        {
            let mut inner = self.inner.lock().await;
            let ids: Vec<String> = inner.store.data.networks.iter().filter(|n| n.provider == provider).map(|n| n.id.clone()).collect();
            if choice != Choice::Off && ids.len() > capacity as usize {
                bail!("Your own NetBird can run {capacity} networks in ZeroHub, and you have {}.", ids.len());
            }
            if choice != before {
                for id in ids {
                    // Missing if it is being removed at this moment.
                    moving.extend(inner.tasks.remove(&id).map(|task| (id, task)));
                }
            }
        }
        // Not under the lock: a server can take a while to answer, and the interface keeps asking.
        let mut waits = vec![];
        for (_, task) in &moving {
            let (reply, rx) = oneshot::channel();
            if task.send(Order::Stop { forget: false, reply }).await.is_ok() {
                waits.push(rx);
            }
        }
        for rx in waits {
            let _ = rx.await;
        }
        let mut inner = self.inner.lock().await;
        let Inner { store, tasks } = &mut *inner;
        store.data.preferences.choices.insert(provider, choice);
        if choice == Choice::Off {
            store.data.networks.iter_mut().filter(|n| n.provider == provider).for_each(|n| n.enabled = false);
        } else {
            store.fit_slots(provider, capacity);
        }
        let saved = store.save();
        self.shared.board().preferences = store.data.preferences.clone();
        for (id, _) in moving {
            let Ok(net) = store.get(&id) else { continue };
            // Not one that waits for a sign-in: that is up to the user.
            let wanted = net.enabled && self.shared.cfg.paths.signed_in(&id).exists();
            tasks.insert(id, task::spawn(self.shared.clone(), net.clone(), wanted));
        }
        saved?;
        if choice != before {
            self.shared.cfg.clients.forget(before)?;
        }
        Ok(())
    }

    async fn set_preferences(&self, change: impl FnOnce(&mut zerohub_core::model::Preferences)) -> Result<()> {
        let mut inner = self.inner.lock().await;
        change(&mut inner.store.data.preferences);
        inner.store.save()?;
        self.shared.board().preferences = inner.store.data.preferences.clone();
        let tasks: Vec<_> = inner.tasks.values().cloned().collect();
        drop(inner);
        // Networks that lose a route give it up before another one takes it.
        for losing in [true, false] {
            for task in &tasks {
                let (reply, rx) = oneshot::channel();
                if task.send(Order::Routes { losing, reply }).await.is_ok() {
                    let _ = rx.await;
                }
            }
        }
        Ok(())
    }

    /// Stops every client and removes the DNS rules.
    pub async fn shutdown(&self) {
        let tasks = std::mem::take(&mut self.inner.lock().await.tasks);
        let mut waits = vec![];
        for task in tasks.values() {
            let (tx, rx) = oneshot::channel();
            if task.send(Order::Stop { forget: false, reply: tx }).await.is_ok() {
                waits.push(rx);
            }
        }
        for rx in waits {
            let _ = rx.await;
        }
    }
}
