//! The tabs of one window.

pub mod closed;
pub mod groups;

use super::own::OwnPage;
use super::page::Page;
#[cfg(test)]
use super::sections::Section;
use super::site::Permission;
use super::weight::Weight;
use groups::Group;

/// The title of a tab with nothing opened in it yet.
pub const NEW_TAB: &str = "New tab";

/// The zoom levels in percent, as browsers step through them.
pub const ZOOM_STEPS: [u16; 17] = [
    25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500,
];

/// The next level up from `zoom`; the top one stays.
pub fn zoom_up(zoom: u16) -> u16 {
    ZOOM_STEPS
        .iter()
        .find(|step| **step > zoom)
        .copied()
        .unwrap_or(zoom)
}

/// The next level down from `zoom`; the bottom one stays.
pub fn zoom_down(zoom: u16) -> u16 {
    ZOOM_STEPS
        .iter()
        .rev()
        .find(|step| **step < zoom)
        .copied()
        .unwrap_or(zoom)
}

/// Where `zoom` stands on a slider, from 0 to 1. Twice the size is always the
/// same distance, so 100% is near the middle.
pub fn zoom_share(zoom: u16) -> f32 {
    let (least, most) = zoom_ends();
    (f32::from(zoom) / least).ln() / (most / least).ln()
}

/// The zoom at `share` of a slider, in steps of 5; near 100% it is 100%.
pub fn zoom_at(share: f32) -> u16 {
    let share = share.clamp(0., 1.);
    if (share - zoom_share(100)).abs() < 0.025 {
        return 100;
    }
    let (least, most) = zoom_ends();
    let zoom = least * (most / least).powf(share);
    (zoom / 5.).round() as u16 * 5
}

fn zoom_ends() -> (f32, f32) {
    let [least, .., most] = ZOOM_STEPS;
    (least.into(), most.into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: u64,
    pub title: String,
    /// `None` for the new tab page.
    pub address: Option<String>,
    pub page: Page,
    /// The page a loading tab turns into.
    arriving: Option<Page>,
    back: Vec<String>,
    forward: Vec<String>,
    /// The zoom of the page in percent, from the first of `ZOOM_STEPS` to the last.
    pub zoom: u16,
    /// The site `zoom` was chosen for: another site starts at its own.
    pub zoomed_site: String,
    /// It has given its memory back and loads again when it is shown.
    pub asleep: bool,
    /// What the page has asked for and was not answered yet.
    pub asks: Option<Permission>,
    /// What the page weighs, once it is known.
    pub weight: Option<Weight>,
    /// The group it is in.
    pub group: Option<u64>,
    /// The page plays sound now: the engine says so, the demo sets it (AC48).
    pub audible: bool,
    /// The owner silenced the tab; it stays silent whatever page it shows.
    pub muted: bool,
}

/// What the mark of sound on a tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Silent,
    /// Sound is live: the page plays it.
    Playing,
    /// The tab is silenced, playing or not.
    Muted,
}

impl Tab {
    fn new(id: u64, address: Option<&str>) -> Tab {
        Tab {
            id,
            title: title_at(address),
            address: address.map(String::from),
            page: page_at(address),
            arriving: None,
            back: Vec::new(),
            forward: Vec::new(),
            zoom: 100,
            zoomed_site: address.map_or("", host).to_string(),
            asleep: false,
            asks: None,
            weight: None,
            group: None,
            audible: false,
            muted: false,
        }
    }

    pub fn sound(&self) -> Sound {
        if self.muted {
            Sound::Muted
        } else if self.audible {
            Sound::Playing
        } else {
            Sound::Silent
        }
    }

    /// Silences the tab, or lets it be heard again.
    pub fn toggle_mute(&mut self) {
        self.muted ^= true;
    }

    /// What the tab is called wherever it is named (its row, the window, the
    /// closed tabs, a new bookmark): a page without a title goes by its address.
    pub fn name(&self) -> &str {
        match (self.title.is_empty(), self.address.as_deref()) {
            (false, _) => &self.title,
            (true, Some(address)) => address,
            (true, None) => NEW_TAB,
        }
    }

    /// The letter on the disc when a site has no icon of its own.
    pub fn letter(&self) -> char {
        first_letter(self.address.as_deref().map_or(&*self.title, host))
    }

    /// Opens `address` here; where the tab was stays one step back.
    pub fn go(&mut self, address: &str) {
        self.leave_for(Some(address.to_string()));
    }

    /// Shows the new tab page here, keeping the page it replaces one step back.
    pub fn show_new_tab(&mut self) {
        self.leave_for(None);
    }

    fn leave_for(&mut self, address: Option<String>) {
        if let Some(current) = self.address.take() {
            self.back.push(current);
        }
        self.forward.clear();
        self.arrive_at(address);
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// One step back; `false` when there is none.
    pub fn back(&mut self) -> bool {
        let Some(previous) = self.back.pop() else {
            return false;
        };
        if let Some(current) = self.address.take() {
            self.forward.push(current);
        }
        self.arrive_at(Some(previous));
        true
    }

    /// One step forward; `false` when there is none.
    pub fn forward(&mut self) -> bool {
        let Some(next) = self.forward.pop() else {
            return false;
        };
        if let Some(current) = self.address.take() {
            self.back.push(current);
        }
        self.arrive_at(Some(next));
        true
    }

    fn arrive_at(&mut self, address: Option<String>) {
        self.title = title_at(address.as_deref());
        self.page = page_at(address.as_deref());
        self.arriving = None;
        self.weight = None;
        self.asleep = false;
        self.asks = None;
        // A page that arrives is silent until it plays.
        self.audible = false;
        self.address = address;
    }

    /// The next level up; the top one stays.
    pub fn zoom_in(&mut self) {
        self.zoom = zoom_up(self.zoom);
    }

    /// The next level down; the bottom one stays.
    pub fn zoom_out(&mut self) {
        self.zoom = zoom_down(self.zoom);
    }

    pub fn zoom_reset(&mut self) {
        self.zoom = 100;
    }

    /// The page of the browser this tab shows.
    pub fn own_page(&self) -> Option<OwnPage> {
        match self.target() {
            Page::Own(page) => Some(*page),
            _ => None,
        }
    }

    /// The address of a site; the new tab page and the pages of the browser
    /// have none.
    pub fn site_address(&self) -> Option<&str> {
        self.address
            .as_deref()
            .filter(|_| self.own_page().is_none())
    }

    /// Whether the page is on its way from the site or came from it: false
    /// for a site that can't be found or a computer that is offline (AC50).
    pub fn reached(&self) -> bool {
        !matches!(self.target(), Page::Trouble(trouble) if !trouble.reached())
    }

    pub fn is_loading(&self) -> bool {
        self.page == Page::Loading
    }

    /// Starts loading; the tab turns into `page` when it ends. What the page
    /// played stops with it.
    pub fn begin_load(&mut self, page: Page) {
        self.arriving = Some(page);
        self.page = Page::Loading;
        self.audible = false;
    }

    /// Ends the loading, by its time or by the stop button.
    pub fn finish_load(&mut self) {
        if let Some(page) = self.arriving.take() {
            self.page = page;
        }
    }

    /// The page the tab shows, or the one it is loading.
    pub fn target(&self) -> &Page {
        self.arriving.as_ref().unwrap_or(&self.page)
    }
}

/// The page a tab shows the moment it arrives at `address`: the pages of the
/// browser need no loading, a site is a page nobody has drawn yet.
fn page_at(address: Option<&str>) -> Page {
    match address {
        None => Page::NewTab,
        Some(address) => OwnPage::from_address(address).map_or(Page::NoPicture, Page::Own),
    }
}

fn title_at(address: Option<&str>) -> String {
    match address {
        None => NEW_TAB.to_string(),
        Some(address) => OwnPage::from_address(address).map_or_else(
            || host(address).to_string(),
            |page| page.title().to_string(),
        ),
    }
}

/// The first letter or digit of a name, upper case; `?` when it has none.
pub fn first_letter(name: &str) -> char {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map_or('?', |c| c.to_ascii_uppercase())
}

/// The host of an address, without `www.`.
pub fn host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// Never empty: closing the last tab leaves a new one.
#[derive(Clone, Debug)]
pub struct Tabs {
    list: Vec<Tab>,
    active: usize,
    next_id: u64,
    /// The zoom a new tab starts at.
    new_zoom: u16,
    groups: Vec<Group>,
}

impl Default for Tabs {
    fn default() -> Tabs {
        let mut tabs = Tabs::empty();
        tabs.open(None);
        tabs
    }
}

impl Tabs {
    /// For the moment before the first tab is put in.
    fn empty() -> Tabs {
        Tabs {
            list: Vec::new(),
            active: 0,
            next_id: 0,
            new_zoom: 100,
            groups: Vec::new(),
        }
    }

    pub fn list(&self) -> &[Tab] {
        &self.list
    }

    pub fn active(&self) -> &Tab {
        &self.list[self.active]
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        &mut self.list[self.active]
    }

    #[cfg(test)]
    pub fn active_position(&self) -> usize {
        self.active
    }

    pub fn is_active(&self, id: u64) -> bool {
        self.active().id == id
    }

    /// The tab that shows `page`, or another section of it, if one does.
    pub fn showing(&self, page: OwnPage) -> Option<u64> {
        self.list
            .iter()
            .find(|tab| tab.own_page().is_some_and(|own| own.same_page(page)))
            .map(|tab| tab.id)
    }

    /// The zoom tabs that open from now on start at.
    pub fn set_new_zoom(&mut self, zoom: u16) {
        self.new_zoom = zoom;
    }

    /// Every tab of a site has the zoom of the site.
    pub fn zoom_site(&mut self, site: &str, zoom: u16) {
        for tab in &mut self.list {
            if tab.site_address().map(host) == Some(site) {
                tab.zoom = zoom;
            }
        }
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.list.iter_mut().find(|tab| tab.id == id)
    }

    /// Opens a tab and shows it: a site next to the active tab it comes from and
    /// in its group, a page of the browser after that group, an empty tab at the
    /// end, where the button for it stands.
    pub fn open(&mut self, address: Option<&str>) -> u64 {
        let end = self.list.len();
        let (at, group) = match address {
            Some(address) if end > 0 => match OwnPage::from_address(address) {
                None => (self.active + 1, self.active().group),
                Some(_) => (self.outside(self.active + 1), None),
            },
            _ => (end, None),
        };
        self.insert(at, self.fresh(address), group)
    }

    /// An empty tab right below another, in the same group.
    pub fn open_below(&mut self, id: u64) {
        if let Some(at) = self.position(id) {
            let group = self.list[at].group;
            self.insert(at + 1, self.fresh(None), group);
        }
    }

    /// An empty tab at the end of a group, which unfolds to show it.
    pub fn open_in(&mut self, group: u64) {
        if let Some(span) = self.span(group) {
            self.insert(span.end, self.fresh(None), Some(group));
        }
        if let Some(group) = self.group_mut(group) {
            group.folded = false;
        }
    }

    /// The same page with the same way back, right below.
    pub fn duplicate(&mut self, id: u64) {
        if let Some(at) = self.position(id) {
            let mut tab = self.list[at].clone();
            let group = tab.group;
            tab.finish_load();
            tab.id = self.next_id;
            self.insert(at + 1, tab, group);
        }
    }

    /// A new tab with the next id and the zoom new tabs start at.
    fn fresh(&self, address: Option<&str>) -> Tab {
        let mut tab = Tab::new(self.next_id, address);
        tab.zoom = self.new_zoom;
        tab
    }

    /// Puts in a tab that has the next id, and shows it.
    fn insert(&mut self, at: usize, mut tab: Tab, group: Option<u64>) -> u64 {
        self.next_id += 1;
        let id = tab.id;
        tab.group = group;
        self.list.insert(at, tab);
        self.active = at;
        id
    }

    pub fn activate(&mut self, id: u64) {
        if let Some(at) = self.position(id) {
            self.active = at;
        }
    }

    /// The tab after the active one; the last is followed by the first. Tabs
    /// folded away are passed by, here and below.
    pub fn activate_next(&mut self) {
        self.step(1);
    }

    pub fn activate_previous(&mut self) {
        self.step(-1);
    }

    fn step(&mut self, by: isize) {
        let shown = self.shown();
        let at = shown.iter().position(|at| *at == self.active);
        let next = at.map_or(0, |at| at as isize + by);
        self.active = shown[next.rem_euclid(shown.len() as isize) as usize];
    }

    /// Tab `number` counted from 1; a number past the last tab does nothing.
    pub fn activate_number(&mut self, number: usize) {
        let shown = self.shown();
        let at = number.checked_sub(1).and_then(|at| shown.get(at));
        self.active = at.copied().unwrap_or(self.active);
    }

    pub fn activate_last(&mut self) {
        self.active = self.shown().last().copied().unwrap_or(self.active);
    }

    pub fn position(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|tab| tab.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::page::Trouble;

    fn titles(tabs: &Tabs) -> Vec<&str> {
        tabs.list().iter().map(|tab| &*tab.title).collect()
    }

    #[test]
    fn the_slider_goes_from_the_least_zoom_to_the_most_and_holds_at_100() {
        assert_eq!((zoom_at(-1.), zoom_at(0.), zoom_at(1.)), (25, 25, 500));
        for zoom in [25, 50, 100, 200, 400, 500] {
            assert_eq!(zoom_at(zoom_share(zoom)), zoom);
        }
        let middle = zoom_share(100);
        assert_eq!(zoom_at(middle + 0.02), 100);
        assert_eq!(zoom_at(middle - 0.02), 100);
        assert!(zoom_at(middle + 0.04) > 105);
        assert!((zoom_share(200) - middle - (middle - zoom_share(50))).abs() < 0.001);
    }

    #[test]
    fn a_tab_is_heard_until_it_is_silenced_and_a_new_page_starts_silent() {
        let mut tab = Tab::new(1, Some("https://radio.example/live"));
        assert_eq!(tab.sound(), Sound::Silent);
        tab.audible = true;
        assert_eq!(tab.sound(), Sound::Playing);
        tab.toggle_mute();
        assert_eq!(tab.sound(), Sound::Muted);
        // Silenced is the owner's word: it holds over the next page.
        tab.go("https://news.example/");
        assert!(!tab.audible);
        assert_eq!(tab.sound(), Sound::Muted);
        tab.toggle_mute();
        assert_eq!(tab.sound(), Sound::Silent);
        tab.audible = true;
        tab.begin_load(Page::NewTab);
        assert_eq!(tab.sound(), Sound::Silent, "a reload stops what played");
    }

    #[test]
    fn a_window_starts_with_an_empty_tab() {
        let tabs = Tabs::default();
        assert_eq!(titles(&tabs), [NEW_TAB]);
        assert!(tabs.is_active(tabs.list()[0].id));
        assert_eq!(tabs.active().letter(), 'N');
    }

    #[test]
    fn a_page_opens_next_to_the_active_tab_and_an_empty_tab_at_the_end() {
        let mut tabs = Tabs::default();
        let first = tabs.active().id;
        tabs.open(Some("https://burakov.net/"));
        tabs.activate(first);
        let docs = tabs.open(Some("https://docs.burakov.net/cronch"));
        assert_eq!(titles(&tabs), [NEW_TAB, "docs.burakov.net", "burakov.net"]);
        assert!(tabs.is_active(docs));
        assert_eq!(tabs.active().letter(), 'D');
        tabs.activate(first);
        let empty = tabs.open(None);
        assert_eq!(tabs.active_position(), 3);
        assert!(tabs.is_active(empty));
    }

    #[test]
    fn closing_shows_the_next_tab_or_the_previous_one_at_the_end() {
        let mut tabs = Tabs::default();
        let first = tabs.active().id;
        let middle = tabs.open(Some("https://wpt.fyi/"));
        let last = tabs.open(Some("https://www.servo.org/blog"));
        assert_eq!(tabs.active().title, "servo.org");
        tabs.activate(middle);
        tabs.close(middle);
        assert!(tabs.is_active(last));
        tabs.close(last);
        assert!(tabs.is_active(first));
        tabs.close(first);
        assert_eq!(titles(&tabs), [NEW_TAB]);
        assert!(!tabs.is_active(first));
        tabs.close(first);
        assert_eq!(tabs.list().len(), 1);
    }

    #[test]
    fn closing_a_tab_before_the_active_one_keeps_it_active() {
        let mut tabs = Tabs::default();
        let first = tabs.active().id;
        let second = tabs.open(Some("https://test262.fyi/"));
        tabs.close(first);
        assert!(tabs.is_active(second));
        tabs.activate(first);
        assert!(tabs.is_active(second));
    }

    #[test]
    fn a_host_is_read_without_its_scheme_and_www() {
        assert_eq!(host("https://www.wikipedia.org/wiki/Star"), "wikipedia.org");
        assert_eq!(host("example.com?q=1"), "example.com");
        let mut odd = Tab::new(0, Some("https://---/"));
        odd.title.clear();
        assert_eq!(odd.letter(), '?');
    }

    #[test]
    fn only_a_missing_site_or_no_network_leaves_the_site_unreached() {
        let mut tab = Tab::new(1, Some("https://weather.example/lviv"));
        assert!(tab.reached(), "a page on its way");
        tab.page = Page::Trouble(Trouble::Offline);
        assert!(!tab.reached());
        tab.page = Page::Trouble(Trouble::NotFound);
        assert!(!tab.reached());
        tab.page = Page::Trouble(Trouble::Certificate);
        assert!(tab.reached(), "an expired certificate came from the site");
        tab.page = Page::Picture(crate::demo::NIGHT_SKY);
        assert!(tab.reached());
    }

    #[test]
    fn a_page_without_a_title_goes_by_its_address() {
        let mut tab = Tab::new(1, Some("https://kitchen-notes.example/sourdough-week"));
        tab.title = "Sourdough, day by day".into();
        assert_eq!(tab.name(), "Sourdough, day by day");
        tab.title.clear();
        assert_eq!(tab.name(), "https://kitchen-notes.example/sourdough-week");
        let mut empty = Tab::new(2, None);
        empty.title.clear();
        assert_eq!(empty.name(), NEW_TAB);
    }

    #[test]
    fn going_somewhere_keeps_the_way_back_and_drops_the_way_forward() {
        let mut tabs = Tabs::default();
        let tab = tabs.active_mut();
        assert!(!tab.can_go_back() && !tab.can_go_forward());
        tab.go("https://one.example/");
        assert!(!tab.can_go_back());
        tab.go("https://two.example/");
        assert!(tab.can_go_back());
        assert!(tab.back());
        assert_eq!(tab.address.as_deref(), Some("https://one.example/"));
        assert!(tab.can_go_forward());
        tab.go("https://three.example/");
        assert!(!tab.can_go_forward());
        assert_eq!(tab.title, "three.example");
    }

    #[test]
    fn back_and_forward_walk_the_pages_and_stop_at_the_ends() {
        let mut tabs = Tabs::default();
        let tab = tabs.active_mut();
        assert!(!tab.back() && !tab.forward());
        tab.go("https://one.example/");
        tab.go("https://two.example/");
        tab.go("https://three.example/");
        assert!(tab.back() && tab.back());
        assert!(!tab.back());
        assert_eq!(tab.address.as_deref(), Some("https://one.example/"));
        assert!(tab.forward() && tab.forward());
        assert!(!tab.forward());
        assert_eq!(tab.address.as_deref(), Some("https://three.example/"));
    }

    #[test]
    fn the_new_tab_page_keeps_the_page_it_replaces_one_step_back() {
        let mut tabs = Tabs::default();
        let tab = tabs.active_mut();
        tab.go("https://one.example/");
        tab.show_new_tab();
        assert_eq!(tab.page, Page::NewTab);
        assert_eq!(tab.title, NEW_TAB);
        assert!(tab.back());
        assert_eq!(tab.address.as_deref(), Some("https://one.example/"));
    }

    #[test]
    fn a_loading_tab_turns_into_the_page_it_was_loading() {
        let mut tabs = Tabs::default();
        let tab = tabs.active_mut();
        tab.go("https://one.example/");
        tab.begin_load(Page::Picture("demo/one.png"));
        assert!(tab.is_loading());
        assert_eq!(tab.target(), &Page::Picture("demo/one.png"));
        tab.finish_load();
        assert!(!tab.is_loading());
        assert_eq!(tab.page, Page::Picture("demo/one.png"));
        tab.finish_load();
        assert_eq!(tab.page, Page::Picture("demo/one.png"));
    }

    #[test]
    fn going_elsewhere_ends_a_load_in_progress() {
        let mut tabs = Tabs::default();
        let tab = tabs.active_mut();
        tab.go("https://one.example/");
        tab.begin_load(Page::NoPicture);
        tab.go("https://two.example/");
        assert!(!tab.is_loading());
        assert_eq!(tab.target(), &Page::NoPicture);
    }

    #[test]
    fn tabs_are_activated_next_previous_by_number_and_last() {
        let mut tabs = Tabs::default();
        let first = tabs.active().id;
        let second = tabs.open(Some("https://two.example/"));
        let third = tabs.open(Some("https://three.example/"));
        tabs.activate_next();
        assert!(tabs.is_active(first));
        tabs.activate_previous();
        assert!(tabs.is_active(third));
        tabs.activate_number(2);
        assert!(tabs.is_active(second));
        tabs.activate_number(9);
        tabs.activate_number(0);
        assert!(tabs.is_active(second));
        tabs.activate_last();
        assert!(tabs.is_active(third));
        assert_eq!(tabs.active_position(), 2);
        assert!(tabs.get_mut(first).is_some());
        assert!(tabs.get_mut(99).is_none());
    }

    #[test]
    fn zoom_steps_through_the_levels_and_stops_at_the_ends() {
        let mut tab = Tabs::default().active().clone();
        assert_eq!(tab.zoom, 100);
        tab.zoom_in();
        tab.zoom_in();
        assert_eq!(tab.zoom, 125);
        for _ in 0..4 {
            tab.zoom_out();
        }
        assert_eq!(tab.zoom, 80);
        tab.zoom_reset();
        assert_eq!(tab.zoom, 100);
        for _ in 0..30 {
            tab.zoom_in();
        }
        assert_eq!(tab.zoom, 500);
        for _ in 0..30 {
            tab.zoom_out();
        }
        assert_eq!(tab.zoom, 25);
    }

    #[test]
    fn a_page_of_the_browser_arrives_at_once_with_its_own_title() {
        let mut tabs = Tabs::default();
        let tab = tabs.active_mut();
        tab.go("anticenter://history");
        assert_eq!(tab.page, Page::Own(OwnPage::History));
        assert_eq!(tab.title, "History");
        assert_eq!(tab.own_page(), Some(OwnPage::History));
        assert_eq!(tab.site_address(), None);
        tab.go("https://one.example/");
        assert_eq!(tab.site_address(), Some("https://one.example/"));
        assert!(tab.back());
        assert_eq!(tab.page, Page::Own(OwnPage::History));
        assert_eq!(tab.title, "History");
        tab.show_new_tab();
        assert_eq!(tab.site_address(), None);
    }

    #[test]
    fn the_tab_that_shows_a_page_of_the_browser_is_found() {
        let mut tabs = Tabs::default();
        let first = tabs.active().id;
        assert_eq!(tabs.showing(OwnPage::Passwords), None);
        let passwords = tabs.open(Some("anticenter://passwords"));
        tabs.activate(first);
        assert_eq!(tabs.showing(OwnPage::Passwords), Some(passwords));
        assert_eq!(tabs.showing(OwnPage::History), None);
    }

    #[test]
    fn every_tab_has_its_own_zoom() {
        let mut tabs = Tabs::default();
        let first = tabs.active().id;
        tabs.active_mut().zoom_in();
        tabs.open(Some("https://wpt.fyi/"));
        assert_eq!(tabs.active().zoom, 100);
        tabs.activate(first);
        assert_eq!(tabs.active().zoom, 110);
    }

    #[test]
    fn a_new_tab_starts_at_the_zoom_the_settings_ask_for() {
        let mut tabs = Tabs::default();
        tabs.set_new_zoom(125);
        assert_eq!(tabs.active().zoom, 100, "the open tab keeps its zoom");
        tabs.open(None);
        assert_eq!(tabs.active().zoom, 125);
        assert_eq!(zoom_up(125), 150);
        assert_eq!(zoom_down(25), 25);
    }

    #[test]
    fn another_section_of_the_settings_is_the_same_page() {
        let mut tabs = Tabs::default();
        let settings = tabs.open(Some("anticenter://settings/sync"));
        assert_eq!(
            tabs.showing(OwnPage::Settings(Section::General)),
            Some(settings)
        );
    }
}
