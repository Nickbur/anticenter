//! What a page weighs: what was loaded for it, from where and how fast (AC37).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Document,
    Styles,
    Scripts,
    Images,
    Fonts,
    Data,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Document => "Page",
            Kind::Styles => "Styles",
            Kind::Scripts => "Scripts",
            Kind::Images => "Images",
            Kind::Fonts => "Fonts",
            Kind::Data => "Data",
        }
    }
}

/// The files of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    pub requests: u32,
    /// Bytes as they came through the network, packed.
    pub network: u64,
    /// Bytes that were in the cache already.
    pub cache: u64,
}

impl Part {
    pub fn total(&self) -> u64 {
        self.network + self.cache
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weight {
    /// The kinds the page has, the heaviest first.
    pub parts: Vec<Part>,
    /// Bytes after everything was unpacked.
    pub unpacked: u64,
    /// How many servers the files came from.
    pub servers: u32,
    /// Milliseconds until something was seen, and until all was loaded.
    pub first_shown: u32,
    pub loaded_in: u32,
    /// Bytes of memory the page holds now.
    pub memory: u64,
}

impl Weight {
    pub fn network(&self) -> u64 {
        self.parts.iter().map(|part| part.network).sum()
    }

    pub fn cache(&self) -> u64 {
        self.parts.iter().map(|part| part.cache).sum()
    }

    /// Everything that was loaded, from the network and from the cache.
    pub fn total(&self) -> u64 {
        self.network() + self.cache()
    }

    pub fn requests(&self) -> u32 {
        self.parts.iter().map(|part| part.requests).sum()
    }

    /// The share of the total that came from the cache, in percent.
    pub fn cached(&self) -> u64 {
        self.cache() * 100 / self.total().max(1)
    }

    /// Bytes from the network in one second.
    pub fn speed(&self) -> u64 {
        self.network() * 1000 / u64::from(self.loaded_in.max(1))
    }

    /// What a page weighs that was stopped at `share` of its load, from 0 to 1.
    pub fn stopped_at(&self, share: f32) -> Weight {
        let bytes = |bytes: u64| scaled(bytes, share);
        let count = |count: u32| scaled(count.into(), share) as u32;
        let parts = self.parts.iter().map(|part| Part {
            kind: part.kind,
            requests: count(part.requests),
            network: bytes(part.network),
            cache: bytes(part.cache),
        });
        let loaded_in = count(self.loaded_in);
        Weight {
            parts: parts.filter(|part| part.requests > 0).collect(),
            unpacked: bytes(self.unpacked),
            servers: count(self.servers).max(1),
            first_shown: self.first_shown.min(loaded_in),
            loaded_in,
            memory: bytes(self.memory),
        }
    }
}

/// `share` of `whole`.
pub fn scaled(whole: u64, share: f32) -> u64 {
    (whole as f64 * f64::from(share.clamp(0., 1.))).round() as u64
}

/// "840 ms", "1.2 s".
pub fn time_text(milliseconds: u32) -> String {
    if milliseconds < 1000 {
        format!("{milliseconds} ms")
    } else {
        format!("{:.1} s", f64::from(milliseconds) / 1000.)
    }
}

/// What the page at `address` weighs. Only the demo knows: the engine that
/// counts it is not written.
pub fn weight_of(address: &str) -> Option<Weight> {
    #[cfg(debug_assertions)]
    return crate::demo::weight_of(address);
    #[cfg(not(debug_assertions))]
    {
        let _ = address;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Weight {
        let part = |kind, requests, network, cache| Part {
            kind,
            requests,
            network,
            cache,
        };
        Weight {
            parts: vec![
                part(Kind::Images, 6, 600_000, 200_000),
                part(Kind::Document, 1, 20_000, 0),
                part(Kind::Fonts, 2, 0, 180_000),
            ],
            unpacked: 1_600_000,
            servers: 3,
            first_shown: 300,
            loaded_in: 1240,
            memory: 40_000_000,
        }
    }

    #[test]
    fn the_whole_is_the_sum_of_its_parts() {
        let page = page();
        assert_eq!((page.network(), page.cache()), (620_000, 380_000));
        assert_eq!(page.total(), 1_000_000);
        assert_eq!(page.requests(), 9);
        assert_eq!(page.cached(), 38);
        assert_eq!(page.speed(), 500_000);
        assert_eq!(page.parts[0].total(), 800_000);
    }

    #[test]
    fn a_stopped_page_weighs_what_has_come_by_then() {
        let half = page().stopped_at(0.5);
        assert_eq!(half.total(), 500_000);
        assert_eq!(half.loaded_in, 620);
        assert_eq!(half.parts.len(), 3);
        let start = page().stopped_at(0.);
        assert_eq!((start.total(), start.servers), (0, 1));
        assert_eq!((start.first_shown, start.speed()), (0, 0));
        assert!(start.parts.is_empty());
        assert_eq!(start.cached(), 0);
    }

    #[test]
    fn a_time_is_in_milliseconds_until_it_is_a_second() {
        assert_eq!(time_text(840), "840 ms");
        assert_eq!(time_text(1240), "1.2 s");
    }

    #[test]
    fn every_kind_has_its_own_word() {
        let words: std::collections::HashSet<_> = [
            Kind::Document,
            Kind::Styles,
            Kind::Scripts,
            Kind::Images,
            Kind::Fonts,
            Kind::Data,
        ]
        .map(Kind::label)
        .into();
        assert_eq!(words.len(), 6);
    }
}
