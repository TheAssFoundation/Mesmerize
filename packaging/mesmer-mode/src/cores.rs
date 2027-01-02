//! Which cores are the good ones: read from the sizes of the big (L3) cache, never from a list of processors.

use std::{collections::BTreeMap, fmt, fs, path::Path};

/// A set of processor threads, written as the kernel writes it: `0-7,16-23`.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cpus(Vec<u32>);

impl Cpus {
    pub fn parse(text: &str) -> Option<Self> {
        let mut all = Vec::new();
        for part in text.trim().split(',').filter(|part| !part.is_empty()) {
            let (first, last) = part.split_once('-').unwrap_or((part, part));
            let (first, last): (u32, u32) = (first.trim().parse().ok()?, last.trim().parse().ok()?);
            // no machine has this many; a broken file must not fill the memory
            if last < first || last > 65_535 {
                return None;
            }
            all.extend(first..=last);
        }
        all.sort_unstable();
        all.dedup();
        Some(Self(all))
    }

    /// The form systemd takes on the bus: one bit per thread, lowest first.
    pub fn bits(&self) -> Vec<u8> {
        let mut bits = vec![0; self.0.last().map_or(0, |last| *last as usize / 8 + 1)];
        for cpu in &self.0 {
            bits[*cpu as usize / 8] |= 1 << (cpu % 8);
        }
        bits
    }

    /// Both together.
    pub fn with(&self, other: &Self) -> Self {
        let mut all: Vec<u32> = self.0.iter().chain(&other.0).copied().collect();
        all.sort_unstable();
        all.dedup();
        Self(all)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn within(&self, other: &Self) -> bool {
        self.0.iter().all(|cpu| other.0.binary_search(cpu).is_ok())
    }
}

impl fmt::Display for Cpus {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut rest = self.0.iter().copied().peekable();
        let mut comma = "";
        while let Some(first) = rest.next() {
            let mut last = first;
            while rest.next_if_eq(&(last + 1)).is_some() {
                last += 1;
            }
            match last - first {
                0 => write!(f, "{comma}{first}")?,
                _ => write!(f, "{comma}{first}-{last}")?,
            }
            comma = ",";
        }
        Ok(())
    }
}

/// What this processor offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cores {
    /// Two halves with caches of different size.
    Split { cache: Cpus, fast: Cpus },
    /// Nothing to choose from, and why.
    Same(&'static str),
}

/// `sys` is `/sys`, or a made-up one in the tests.
pub fn find(sys: &Path) -> Cores {
    let cpu = sys.join("devices/system/cpu");
    let read = |path: &Path| fs::read_to_string(path).ok();
    let Some(online) = read(&cpu.join("online")).and_then(|text| Cpus::parse(&text)).filter(|online| !online.is_empty()) else {
        return Cores::Same("the kernel does not say which cores there are");
    };
    // every group of cores that shares one cache, with its size
    let mut groups = BTreeMap::<Cpus, u64>::new();
    for number in &online.0 {
        let caches = cpu.join(format!("cpu{number}/cache"));
        let l3 = (0..8)
            .map(|index| caches.join(format!("index{index}")))
            .find(|cache| read(&cache.join("level")).is_some_and(|level| level.trim() == "3"));
        let found = l3.and_then(|cache| {
            let mut shared = Cpus::parse(&read(&cache.join("shared_cpu_list"))?)?;
            shared.0.retain(|cpu| online.0.binary_search(cpu).is_ok());
            Some((shared, bytes(&read(&cache.join("size"))?)?))
        });
        let Some((shared, size)) = found.filter(|(shared, _)| shared.0.binary_search(number).is_ok()) else {
            return Cores::Same("not every core says how much cache it has");
        };
        if groups.insert(shared, size).is_some_and(|before| before != size) {
            return Cores::Same("the cores do not agree on the size of their cache");
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    match &groups[..] {
        [(cache, big), (fast, small)] if big > small && cache.0.len() + fast.0.len() == online.0.len() => {
            Cores::Split { cache: cache.clone(), fast: fast.clone() }
        }
        [_, _] => Cores::Same("both halves of this processor have the same cache"),
        [_] => Cores::Same("all cores of this processor share one cache"),
        _ => Cores::Same("this processor has more than two groups of cores"),
    }
}

fn bytes(text: &str) -> Option<u64> {
    let text = text.trim();
    let (number, unit) = text.split_at(text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len()));
    let unit = match unit {
        "" => 1,
        "K" => 1 << 10,
        "M" => 1 << 20,
        "G" => 1 << 30,
        _ => return None,
    };
    number.parse::<u64>().ok()?.checked_mul(unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Sys(PathBuf);

    impl Drop for Sys {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A made-up /sys: the threads that are on, and groups of (threads, cache size, "" for no L3 at all).
    fn sys(name: &str, online: &str, groups: &[(&str, &str)]) -> Sys {
        let root = std::env::temp_dir().join(format!("mesmer-mode-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cpu = root.join("devices/system/cpu");
        fs::create_dir_all(&cpu).unwrap();
        fs::write(cpu.join("online"), format!("{online}\n")).unwrap();
        for (shared, size) in groups {
            for number in Cpus::parse(shared).unwrap().0 {
                for (index, level, shared, size) in
                    [(0, "1", format!("{number}"), "48K"), (2, "2", format!("{number}"), "1024K"), (3, "3", shared.to_string(), *size)]
                {
                    if size.is_empty() {
                        continue;
                    }
                    let cache = cpu.join(format!("cpu{number}/cache/index{index}"));
                    fs::create_dir_all(&cache).unwrap();
                    fs::write(cache.join("level"), format!("{level}\n")).unwrap();
                    fs::write(cache.join("shared_cpu_list"), format!("{shared}\n")).unwrap();
                    fs::write(cache.join("size"), format!("{size}\n")).unwrap();
                }
            }
        }
        Sys(root)
    }

    fn split(cache: &str, fast: &str) -> Cores {
        Cores::Split { cache: Cpus::parse(cache).unwrap(), fast: Cpus::parse(fast).unwrap() }
    }

    #[test]
    fn lists_as_the_kernel_writes_them() {
        for text in ["0-7,16-23", "0", "0,2,4-5", ""] {
            assert_eq!(Cpus::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Cpus::parse("3,1,2\n").unwrap().to_string(), "1-3");
        assert_eq!(Cpus::parse("0-7,16-23").unwrap().bits(), [0xff, 0, 0xff]);
        assert_eq!(Cpus::parse("9").unwrap().bits(), [0, 2]);
        for broken in ["a", "3-1", "1-", "0-99999999"] {
            assert_eq!(Cpus::parse(broken), None, "{broken}");
        }
    }

    #[test]
    fn two_sizes_are_a_split() {
        // the owner's, read on 1 January 2027
        let s = sys("9950x3d", "0-31", &[("0-7,16-23", "98304K"), ("8-15,24-31", "32768K")]);
        assert_eq!(find(&s.0), split("0-7,16-23", "8-15,24-31"));
        let s = sys("7950x3d-other-way", "0-31", &[("0-7,16-23", "32M"), ("8-15,24-31", "96M")]);
        assert_eq!(find(&s.0), split("8-15,24-31", "0-7,16-23"));
        let s = sys("7900x3d", "0-23", &[("0-5,12-17", "96M"), ("6-11,18-23", "32M")]);
        assert_eq!(find(&s.0), split("0-5,12-17", "6-11,18-23"));
        // some switched off by hand
        let s = sys("some-off", "0-6,8-31", &[("0-7,16-23", "96M"), ("8-15,24-31", "32M")]);
        assert_eq!(find(&s.0), split("0-6,16-23", "8-15,24-31"));
    }

    #[test]
    fn one_size_is_never_split() {
        let same = |s: Sys| assert!(matches!(find(&s.0), Cores::Same(_)), "{:?}", find(&s.0));
        same(sys("9950x", "0-31", &[("0-7,16-23", "32M"), ("8-15,24-31", "32M")]));
        same(sys("7800x3d", "0-15", &[("0-15", "96M")]));
        same(sys("intel", "0-23", &[("0-23", "30720K")]));
        // the low-power cores of some Intels have no L3
        same(sys("intel-lp", "0-15", &[("0-13", "24M"), ("14-15", "")]));
        same(sys("threadripper", "0-31", &[("0-7", "32M"), ("8-15", "32M"), ("16-23", "96M"), ("24-31", "32M")]));
        same(sys("one-half-off", "0-7,16-23", &[("0-7,16-23", "96M"), ("8-15,24-31", "32M")]));
    }

    #[test]
    fn missing_or_broken_files_split_nothing() {
        let same = |s: &Sys| assert!(matches!(find(&s.0), Cores::Same(_)), "{:?}", find(&s.0));
        same(&Sys(PathBuf::from("/nowhere/at/all")));
        let s = sys("missing", "0-31", &[("0-7,16-23", "96M"), ("8-15,24-31", "32M")]);
        fs::remove_file(s.0.join("devices/system/cpu/cpu9/cache/index3/size")).unwrap();
        same(&s);
        let s = sys("broken", "0-31", &[("0-7,16-23", "96M"), ("8-15,24-31", "32M")]);
        fs::write(s.0.join("devices/system/cpu/cpu9/cache/index3/size"), "lots\n").unwrap();
        same(&s);
        let s = sys("disagree", "0-31", &[("0-7,16-23", "96M"), ("8-15,24-31", "32M")]);
        fs::write(s.0.join("devices/system/cpu/cpu9/cache/index3/size"), "96M\n").unwrap();
        same(&s);
    }
}
