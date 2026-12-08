//! 작품 탐색: the trail of opened listings, paging (appended, the row list scrolls) and
//! search inside the open source (ADR 20261031103033).
use super::jobs::{Job, Level, Pending, Reply, Then};
use super::{BROWSE_TITLE, Controller, Engine, LOADING, NO_SOURCES, browse_error};
use crate::catalog::BROWSE_ROWS;
use crate::session::Command;
use kinekino_core::source::{SourceError, SourceItem, SourceItemKind, SourcePage};

impl<E: Engine> Controller<E> {
    pub(super) fn show(&mut self, heading: String, items: Vec<SourceItem>, next: Option<u32>) {
        self.view.browsing = true;
        self.view.browse_heading = heading;
        self.listing = items;
        self.view.browse_listing += 1;
        self.thumbs.reset(self.view.browse_listing);
        self.view.browse_thumbs.clear();
        self.view.browse_thumb_rev += 1;
        self.next_page = next;
        self.view.browse_status.clear();
        self.view.browse_mood = "";
        self.rows();
    }

    fn rows(&mut self) {
        self.view.browse_rows = self
            .listing
            .iter()
            .take(BROWSE_ROWS)
            .map(|i| i.title.clone())
            .collect();
        self.view
            .browse_thumbs
            .resize(self.view.browse_rows.len(), None);
        self.view.browse_more = self.next_page.is_some() && self.listing.len() < BROWSE_ROWS;
        self.view.browse_search = !self.trail.is_empty();
        self.start_browse_thumbs();
    }

    pub(super) fn toggle_browse_layout(&mut self) {
        self.view.browse_grid = !self.view.browse_grid;
        self.prefs_changed();
        self.start_browse_thumbs();
    }

    pub(super) fn start_browse_thumbs(&mut self) {
        if !self.view.browsing || !self.view.browse_grid {
            return;
        }
        let Some(catalog) = &self.catalog else {
            return;
        };
        let listing = self.view.browse_listing;
        if self.thumbs.listing != listing {
            self.thumbs.reset(listing);
        }
        let end = self.view.browse_rows.len();
        let start = self.thumbs.started.min(end);
        let tasks: Vec<(usize, String, String)> = (start..end)
            .filter_map(|i| {
                let item = self.listing.get(i)?;
                let url = item.thumbnail.as_ref()?;
                Some((i, item.reference.provider.clone(), url.clone()))
            })
            .collect();
        self.thumbs.started = end;
        self.thumbs.start(catalog, listing, tasks);
    }

    pub(super) fn settle_thumbs(&mut self) -> bool {
        let listing = self.view.browse_listing;
        let mut changed = false;
        for res in self.thumbs.drain() {
            if res.listing != listing {
                continue;
            }
            if let Ok(img) = res.image
                && let Some(slot) = self.view.browse_thumbs.get_mut(res.index)
            {
                *slot = Some(img);
                self.view.browse_thumb_rev += 1;
                changed = true;
            }
        }
        changed
    }

    pub(super) fn show_sources(&mut self) {
        let sources = self
            .catalog
            .as_ref()
            .map(|c| c.sources())
            .unwrap_or_default();
        if sources.is_empty() {
            self.view.browsing = false;
            self.view.status = NO_SOURCES.into();
            return;
        }
        self.trail.clear();
        self.failed_list = None;
        self.show(BROWSE_TITLE.into(), sources, None);
    }

    /// Asks for `level` off the UI thread; `then` says how the trail changes once it
    /// arrives. A refusal keeps the shown listing and says why.
    fn list(&mut self, level: Level, then: Then) {
        let Some(catalog) = &self.catalog else {
            return;
        };
        let at = level.item.reference.clone();
        let (page, query) = (level.page, level.query.clone());
        let job = Job::List { level, then };
        self.pending = Some(Pending::start(catalog, job, move |c| {
            Reply::Page(match query {
                Some(q) => c.search(&at.provider, &q, page),
                None => c.browse(&at, page),
            })
        }));
        self.view.browse_status = LOADING.into();
        self.view.browse_mood = "loading";
    }

    /// A listing answer for `level`.
    pub(super) fn listed(
        &mut self,
        level: Level,
        then: Then,
        answer: Result<SourcePage, SourceError>,
    ) {
        let page = match answer {
            Ok(p) => {
                self.failed_list = None;
                p
            }
            Err(e) => {
                self.failed_list = Some((level, then));
                self.view.browse_status = browse_error(&e);
                self.view.browse_mood = "error";
                return;
            }
        };
        match then {
            Then::Page => {
                self.listing.extend(page.items);
                self.next_page = page.next_page;
                if let Some(top) = self.trail.last_mut() {
                    top.page = level.page;
                }
                self.view.browse_status.clear();
                self.view.browse_mood = "";
                self.rows();
            }
            Then::Push | Then::Stay => {
                let heading = match &level.query {
                    Some(q) => format!("검색: {q}"),
                    None => level.item.title.clone(),
                };
                if then == Then::Push {
                    self.trail.push(level);
                }
                self.show(heading, page.items, page.next_page);
            }
        }
    }

    pub(super) fn browse(&mut self, command: &Command) {
        match command {
            Command::BrowseItem(i) => {
                let Some(item) = self.listing.get(*i).cloned() else {
                    return;
                };
                if item.kind == SourceItemKind::Playable {
                    self.open_playlist(*i);
                    return;
                }
                let level = Level {
                    item,
                    page: 1,
                    query: None,
                };
                self.list(level, Then::Push);
            }
            Command::BrowseSearch(query) => {
                let query = query.trim();
                let Some(root) = self.trail.first() else {
                    return;
                };
                if query.is_empty() {
                    return;
                }
                let level = Level {
                    item: root.item.clone(),
                    page: 1,
                    query: Some(query.to_owned()),
                };
                self.list(level, Then::Push);
            }
            Command::BrowseMore => {
                let (Some(next), Some(top)) = (self.next_page, self.trail.last().cloned()) else {
                    return;
                };
                self.list(Level { page: next, ..top }, Then::Page);
            }
            Command::BrowseRetry => {
                if let Some((level, then)) = self.failed_list.take() {
                    self.list(level, then);
                } else if let Some(top) = self.trail.last().cloned() {
                    self.list(Level { page: 1, ..top }, Then::Stay);
                } else {
                    self.show_sources();
                }
            }
            Command::BrowseBack => {
                self.failed_list = None;
                if self.trail.pop().is_none() {
                    self.view.browsing = false;
                    return;
                }
                match self.trail.last().cloned() {
                    Some(top) => self.list(Level { page: 1, ..top }, Then::Stay),
                    None => {
                        self.pending = None;
                        self.show_sources();
                    }
                }
            }
            _ => {}
        }
    }
}
