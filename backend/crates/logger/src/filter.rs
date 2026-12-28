use crate::{Category, Config, Level};

pub const LOG_FILTER_ENV: &str = "LOG_FILTER";

const ALL_DIRECTIVE: &str = "all";
const ALL_DIRECTIVE_ALIAS: &str = "*";
const DIRECTIVE_SEPARATOR: char = '=';
const LEVEL_NAMES: [(&str, Level); 5] = [
    ("error", Level::Error),
    ("warn", Level::Warn),
    ("info", Level::Info),
    ("debug", Level::Debug),
    ("trace", Level::Trace),
];
const WARN_ALIAS: &str = "warning";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LogFilter {
    default: Option<Level>,
    categories: [Option<Level>; Category::COUNT],
    invalid: usize,
}

impl LogFilter {
    #[must_use]
    pub fn parse(spec: &str) -> Self {
        let mut filter = Self::default();
        for directive in
            spec.split(|character: char| character == ',' || character.is_ascii_whitespace())
        {
            if directive.is_empty() {
                continue;
            }
            filter.parse_directive(directive);
        }
        filter
    }

    #[must_use]
    pub const fn invalid_directives(&self) -> usize {
        self.invalid
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.default.is_none() && self.categories.iter().all(Option::is_none)
    }

    pub fn apply(&self, levels: &mut [Level; Category::COUNT]) {
        if let Some(default) = self.default {
            levels.fill(default);
        }
        for (level, override_level) in levels.iter_mut().zip(self.categories.iter().copied()) {
            if let Some(override_level) = override_level {
                *level = override_level;
            }
        }
    }

    pub(crate) fn apply_to(&self, mut config: Config) -> Config {
        if self.is_empty() {
            return config;
        }
        self.apply(&mut config.categories);
        if let Some(level) = self.max_requested() {
            config.widen_sinks(level);
        }
        config
    }

    fn max_requested(&self) -> Option<Level> {
        self.default
            .into_iter()
            .chain(self.categories.iter().copied().flatten())
            .max()
    }

    fn parse_directive(&mut self, directive: &str) {
        let Some((name, level)) = directive.split_once(DIRECTIVE_SEPARATOR) else {
            match parse_level(directive) {
                Some(level) => {
                    self.default = Some(level);
                    self.categories.fill(None);
                }
                None => self.invalid = self.invalid.saturating_add(1),
            }
            return;
        };

        let Some(level) = parse_level(level) else {
            self.invalid = self.invalid.saturating_add(1);
            return;
        };

        if name.eq_ignore_ascii_case(ALL_DIRECTIVE)
            || name.eq_ignore_ascii_case(ALL_DIRECTIVE_ALIAS)
        {
            self.default = Some(level);
            self.categories.fill(None);
            return;
        }

        match Category::ALL
            .into_iter()
            .find(|category| category.label().eq_ignore_ascii_case(name))
        {
            Some(category) => self.categories[category.index()] = Some(level),
            None => self.invalid = self.invalid.saturating_add(1),
        }
    }

    pub(crate) fn report_ignored(&self) {
        if self.invalid == 0 {
            return;
        }
        crate::warn!(
            Lifecycle,
            "LOG_FILTER ignored {} invalid directive(s)",
            u64::try_from(self.invalid).unwrap_or(u64::MAX)
        );
    }
}

#[must_use]
pub fn env_log_filter() -> LogFilter {
    std::env::var_os(LOG_FILTER_ENV).map_or_else(LogFilter::default, |value| {
        LogFilter::parse(&value.to_string_lossy())
    })
}

fn parse_level(name: &str) -> Option<Level> {
    if name.eq_ignore_ascii_case(WARN_ALIAS) {
        return Some(Level::Warn);
    }
    LEVEL_NAMES
        .iter()
        .find(|(label, _)| name.eq_ignore_ascii_case(label))
        .map(|(_, level)| *level)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BARE_TRACE: &str = "trace";
    const MIXED: &str = "all=warn Auth=Debug, cache=trace";
    const DEFAULTS: [Level; Category::COUNT] = [Level::Info; Category::COUNT];

    fn parse(spec: &str) -> LogFilter {
        LogFilter::parse(spec)
    }

    fn applied(filter: &LogFilter) -> [Level; Category::COUNT] {
        let mut levels = DEFAULTS;
        filter.apply(&mut levels);
        levels
    }

    #[test]
    fn bare_level_enables_every_category() {
        let levels = applied(&parse(BARE_TRACE));
        assert!(levels.iter().all(|level| *level == Level::Trace));
    }

    #[test]
    fn category_directives_override_only_their_category() {
        let levels = applied(&parse(MIXED));
        assert_eq!(levels[Category::Auth.index()], Level::Debug);
        assert_eq!(levels[Category::Cache.index()], Level::Trace);
        assert_eq!(levels[Category::Api.index()], Level::Warn);
    }

    #[test]
    fn later_directives_win() {
        let category_after_default = applied(&parse("all=warn auth=trace,auth=error"));
        assert_eq!(category_after_default[Category::Auth.index()], Level::Error);
        assert_eq!(category_after_default[Category::Api.index()], Level::Warn);

        let default_after_category = applied(&parse("auth=trace all=warn"));
        assert_eq!(default_after_category[Category::Auth.index()], Level::Warn);
        assert_eq!(default_after_category[Category::Api.index()], Level::Warn);
    }

    #[test]
    fn unknown_directives_are_counted_not_applied() {
        let filter = parse("auth=debug,nonsense=info,auth=verbose,*=loud");
        assert_eq!(filter.invalid_directives(), 3);
        let levels = applied(&filter);
        assert_eq!(levels[Category::Auth.index()], Level::Debug);
        assert_eq!(levels[Category::Cache.index()], Level::Info);
    }

    #[test]
    fn empty_and_whitespace_specs_are_ignored() {
        assert!(parse("").is_empty());
        assert!(parse(" ,,  , ").is_empty());
        assert_eq!(parse(" ,,  , ").invalid_directives(), 0);
    }

    #[test]
    fn warning_alias_maps_to_warn() {
        assert_eq!(
            applied(&parse("cache=warning"))[Category::Cache.index()],
            Level::Warn
        );
    }

    #[test]
    fn apply_to_widens_configured_sinks() {
        let config = Config {
            console: Some(crate::ConsoleConfig {
                level: Level::Info,
                ..crate::ConsoleConfig::default()
            }),
            file: Some(crate::FileConfig {
                level: Level::Info,
                ..crate::FileConfig::default()
            }),
            ..Config::default()
        };

        let filtered = parse("auth=trace").apply_to(config.clone());
        assert_eq!(filtered.console.as_ref().unwrap().level, Level::Trace);
        assert_eq!(filtered.file.as_ref().unwrap().level, Level::Trace);
        assert_eq!(filtered.categories[Category::Auth.index()], Level::Trace);

        let unchanged = parse("").apply_to(config);
        assert_eq!(unchanged.console.as_ref().unwrap().level, Level::Info);
    }

    #[test]
    fn narrowing_does_not_widen_sinks() {
        let config = Config {
            console: Some(crate::ConsoleConfig {
                level: Level::Trace,
                ..crate::ConsoleConfig::default()
            }),
            ..Config::default()
        };
        let filtered = parse("auth=error").apply_to(config);
        assert_eq!(filtered.console.as_ref().unwrap().level, Level::Trace);
    }
}
