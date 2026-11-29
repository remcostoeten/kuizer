use std::collections::HashSet;
use std::fmt;

use toml::{Table, Value};

use super::{
    Config, DEFAULT_ZOOM, DeleteConfig, DeleteMode, Excludes, MAX_SIZE_THREADS, MAX_ZOOM, MIN_ZOOM,
};
use crate::detect::{Detector, builtin_rules};
use crate::keymap::Keymap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigWarning {
    pub key: String,
    pub message: String,
    pub widens_scope: bool,
}

const NARROWING_SECTIONS: [&str; 4] = ["appearance", "route_shortcuts", "rules", "keys"];

fn widens_scope(key: &str) -> bool {
    let section = key.split(['.', '[']).next().unwrap_or_default();
    !NARROWING_SECTIONS.contains(&section)
}

impl ConfigWarning {
    pub(crate) fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        let key = key.into();
        Self {
            widens_scope: widens_scope(&key),
            key,
            message: message.into(),
        }
    }

    pub(crate) fn note(key: &str, message: String) -> Self {
        Self {
            key: key.to_owned(),
            message,
            widens_scope: false,
        }
    }
}

/// @name rejected_scope
/// @description Lists the rejected settings whose fallback may make a removal reach further
/// than the user configured: scan scope, detection, deletion, git, unknown sections and a file
/// that could not be read or parsed at all. Unattended removal must refuse while this is not
/// empty. A file-wide problem is named `the config file`.
///
/// @example
/// let rejected = rejected_scope(&loaded.warnings);
/// if !rejected.is_empty() {
///     return Err(AppError::ScopeRejected(rejected.join(", ")));
/// }
pub fn rejected_scope(warnings: &[ConfigWarning]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for warning in warnings.iter().filter(|warning| warning.widens_scope) {
        let key = if warning.key.is_empty() {
            "the config file".to_owned()
        } else {
            format!("`{}`", warning.key)
        };
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.key.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "`{}`: {}", self.key, self.message)
        }
    }
}

fn accepts(root: &Table) -> Result<(), String> {
    root.clone()
        .try_into::<Config>()
        .map(drop)
        .map_err(|error| error.message().to_owned())
}

fn at<'a>(root: &'a mut Table, path: &[String]) -> Option<&'a mut Table> {
    path.iter().try_fold(root, |table, segment| {
        table.get_mut(segment)?.as_table_mut()
    })
}

fn dotted(path: &[String], key: &str) -> String {
    path.iter()
        .map(String::as_str)
        .chain([key])
        .collect::<Vec<_>>()
        .join(".")
}

fn try_set(root: &mut Table, path: &[String], key: &str, value: Value) -> Result<(), String> {
    let Some(table) = at(root, path) else {
        return Err("not a table".to_owned());
    };
    let previous = table.insert(key.to_owned(), value);
    let outcome = accepts(root);
    if outcome.is_err()
        && let Some(table) = at(root, path)
    {
        match previous {
            Some(previous) => {
                table.insert(key.to_owned(), previous);
            }
            None => {
                table.remove(key);
            }
        }
    }
    outcome
}

fn absorb_items(
    root: &mut Table,
    path: &[String],
    key: &str,
    items: Vec<Value>,
    warnings: &mut Vec<ConfigWarning>,
) {
    let offered = items.len();
    for (index, item) in items.into_iter().enumerate() {
        let pushed = at(root, path)
            .and_then(|table| table.get_mut(key)?.as_array_mut())
            .map(|array| array.push(item));
        let outcome = match pushed {
            Some(()) => accepts(root),
            None => Err("not a list".to_owned()),
        };
        if let Err(message) = outcome {
            if let Some(array) = at(root, path)
                .and_then(|table| table.get_mut(key))
                .and_then(Value::as_array_mut)
            {
                array.pop();
            }
            warnings.push(ConfigWarning::new(
                format!("{}[{index}]", dotted(path, key)),
                message,
            ));
        }
    }
    if let Some(table) = at(root, path)
        && offered > 0
        && table
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    {
        table.remove(key);
    }
}

fn absorb(
    root: &mut Table,
    path: &mut Vec<String>,
    user: Table,
    warnings: &mut Vec<ConfigWarning>,
) {
    for (key, value) in user {
        let whole = match value {
            Value::Table(inner) => {
                if try_set(root, path, &key, Value::Table(Table::new())).is_ok() {
                    path.push(key);
                    absorb(root, path, inner, warnings);
                    path.pop();
                    continue;
                }
                Value::Table(inner)
            }
            other => other,
        };
        let Err(message) = try_set(root, path, &key, whole.clone()) else {
            continue;
        };
        if path.first().is_none_or(|section| section != "keys")
            && let Value::Array(items) = whole
            && try_set(root, path, &key, Value::Array(Vec::new())).is_ok()
        {
            absorb_items(root, path, &key, items, warnings);
        } else {
            warnings.push(ConfigWarning::new(dotted(path, &key), message));
        }
    }
}

fn from_absorbed(root: Table, warnings: &mut Vec<ConfigWarning>) -> Config {
    root.try_into::<Config>().unwrap_or_else(|error| {
        warnings.push(ConfigWarning::new(
            "",
            format!("the settings could not be read ({error}), using the defaults with cautious deletion"),
        ));
        Config {
            delete: DeleteConfig::cautious(),
            ..Config::default()
        }
    })
}

fn settle(
    config: &mut Config,
    rules_dir: Option<&std::path::Path>,
    warnings: &mut Vec<ConfigWarning>,
) {
    for problem in Keymap::resolve(&config.keys).1 {
        config.keys.remove(&problem.name);
        warnings.push(ConfigWarning::new(
            format!("keys.{}", problem.name),
            problem.message,
        ));
    }
    let mut known: HashSet<String> = if config.detect.builtin_rules {
        builtin_rules().into_iter().map(|rule| rule.name).collect()
    } else {
        HashSet::new()
    };
    let mut had_bad_category = false;
    config.detect.categories.retain(|category| {
        if category.is_rule_category() {
            true
        } else {
            had_bad_category = true;
            warnings.push(ConfigWarning::new(
                "detect.categories",
                format!(
                    "`{}` cannot be used in detect.categories, use dependencies, build, cache or temp",
                    category.as_str()
                ),
            ));
            false
        }
    });
    if had_bad_category && config.detect.categories.is_empty() {
        config.detect.categories = crate::detect::Category::ALL.to_vec();
    }
    config.rules.retain(|rule| {
        let problem = if !rule.category.is_rule_category() {
            Some(format!(
                "`{}` cannot be used in rules, use dependencies, build, cache or temp",
                rule.category.as_str()
            ))
        } else if known.contains(&rule.name) {
            Some(format!("rule `{}` is defined more than once", rule.name))
        } else {
            Detector::new(std::slice::from_ref(rule))
                .err()
                .map(|error| error.to_string())
        };
        match problem {
            Some(message) => {
                warnings.push(ConfigWarning::new(format!("rules.{}", rule.name), message));
                false
            }
            None => {
                known.insert(rule.name.clone());
                true
            }
        }
    });
    if let Some(dir) = rules_dir {
        let pack_rules = super::rules_d::load_rules_dir(dir, &mut known, warnings);
        config.rules.extend(pack_rules);
    }
    config.detect.disabled_rules.retain(|name| {
        let keep = known.contains(name);
        if !keep {
            warnings.push(ConfigWarning::new(
                "detect.disabled_rules",
                format!("unknown rule `{name}`"),
            ));
        }
        keep
    });
    config.scan.exclude.retain(
        |pattern| match Excludes::new(std::slice::from_ref(pattern), &[]) {
            Ok(_) => true,
            Err(error) => {
                warnings.push(ConfigWarning::new("scan.exclude", error.to_string()));
                false
            }
        },
    );
    config.delete.protected.retain(|path| {
        let valid = path.is_absolute() && path.is_dir();
        if !valid {
            warnings.push(ConfigWarning::note(
                "delete.protected",
                format!(
                    "{} is not an existing absolute directory, skipped",
                    path.display()
                ),
            ));
        }
        valid
    });
    if config.scan.size_threads > MAX_SIZE_THREADS {
        warnings.push(ConfigWarning::note(
            "scan.size_threads",
            format!(
                "{} exceeds the maximum of {MAX_SIZE_THREADS}, clamped to {MAX_SIZE_THREADS}",
                config.scan.size_threads
            ),
        ));
        config.scan.size_threads = MAX_SIZE_THREADS;
    }
    if !(MIN_ZOOM..=MAX_ZOOM).contains(&config.appearance.zoom) {
        warnings.push(ConfigWarning::new(
            "appearance.zoom",
            format!(
                "{} is outside {MIN_ZOOM} to {MAX_ZOOM}, using {DEFAULT_ZOOM}",
                config.appearance.zoom
            ),
        ));
        config.appearance.zoom = DEFAULT_ZOOM;
    }
    let mut catalog_names: HashSet<String> = crate::catalog::embedded()
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    config.catalog.locations.retain(|entry| {
        let problem = if catalog_names.contains(&entry.name) {
            Some(format!(
                "catalog entry `{}` is defined more than once",
                entry.name
            ))
        } else {
            crate::catalog::check_entry(entry)
                .err()
                .map(|error| error.to_string())
        };
        match problem {
            Some(message) => {
                warnings.push(ConfigWarning::new(
                    format!("catalog.locations.{}", entry.name),
                    message,
                ));
                false
            }
            None => {
                catalog_names.insert(entry.name.clone());
                true
            }
        }
    });
    config.catalog.disabled.retain(|name| {
        let keep = catalog_names.contains(name);
        if !keep {
            warnings.push(ConfigWarning::new(
                "catalog.disabled",
                format!("unknown catalog entry `{name}`"),
            ));
        }
        keep
    });
    if config.system.timeout_secs == 0 {
        warnings.push(ConfigWarning::new(
            "system.timeout_secs",
            "must be at least 1, using 10",
        ));
        config.system.timeout_secs = crate::system::SystemConfig::default().timeout_secs;
    }
    if config.system.pacman_keep == 0 {
        warnings.push(ConfigWarning::new(
            "system.pacman_keep",
            "must be at least 1, using 2",
        ));
        config.system.pacman_keep = crate::system::SystemConfig::default().pacman_keep;
    }
    if config.system.journal_keep.0 == 0 {
        warnings.push(ConfigWarning::new(
            "system.journal_keep",
            "must be greater than 0, using 500MB",
        ));
        config.system.journal_keep = crate::system::SystemConfig::default().journal_keep;
    }
    if config.big.min_size.0 == 0 {
        warnings.push(ConfigWarning::new(
            "big.min_size",
            "must be greater than 0, using 250MB",
        ));
        config.big.min_size = crate::big::BigConfig::default().min_size;
    }
    if config.big.limit == 0 {
        warnings.push(ConfigWarning::new(
            "big.limit",
            "must be at least 1, using 200",
        ));
        config.big.limit = crate::big::BigConfig::default().limit;
    }
    let policies = std::mem::take(&mut config.policy);
    for (name, policy) in policies {
        match super::policy::validate_policy(config, &name, &policy) {
            Ok(()) => {
                config.policy.insert(name, policy);
            }
            Err(super::ConfigError::Policy {
                policy: policy_name,
                field,
                message,
            }) => {
                warnings.push(ConfigWarning::new(
                    format!("policy.{policy_name}.{field}"),
                    message,
                ));
            }
            Err(error) => {
                warnings.push(ConfigWarning::new(
                    format!("policy.{name}"),
                    error.to_string(),
                ));
            }
        }
    }
}

fn syntax_warning(text: &str, error: &toml::de::Error) -> ConfigWarning {
    let line = error.span().map(|span| {
        text.as_bytes()[..span.start.min(text.len())]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
            + 1
    });
    let message = match line {
        Some(line) => format!("line {line}: {}", error.message()),
        None => error.message().to_owned(),
    };
    ConfigWarning::new("", format!("cannot parse the file: {message}"))
}

impl Config {
    /// @name Config::parse_lenient
    /// @description Parses config text without ever failing. Every setting that does not parse,
    /// is unknown, or does not validate is dropped on its own and reported as a warning, and the
    /// default stays in force for it; list entries are dropped one by one. When a rejected
    /// setting could widen what a removal reaches (see `rejected_scope`), or the file is not
    /// valid TOML at all, deletion falls back to asking for confirmation so a typo can never make
    /// deletion less careful. A `delete.mode` that does not parse, or a file that cannot be read
    /// as a whole, also falls back to the trash, since the user may have asked for it.
    ///
    /// @example
    /// let (config, warnings) = Config::parse_lenient("[scan]\nmin_size = 3.5\n");
    /// assert_eq!(config.scan.min_size, Config::default().scan.min_size);
    /// assert_eq!(warnings.len(), 1);
    pub fn parse_lenient(text: &str) -> (Self, Vec<ConfigWarning>) {
        Self::parse_lenient_with_rules_dir(text, None)
    }

    pub(crate) fn parse_lenient_with_rules_dir(
        text: &str,
        rules_dir: Option<&std::path::Path>,
    ) -> (Self, Vec<ConfigWarning>) {
        let user = match text.parse::<Table>() {
            Ok(user) => user,
            Err(error) => {
                let config = Self {
                    delete: DeleteConfig::cautious(),
                    ..Self::default()
                };
                return (config, vec![syntax_warning(text, &error)]);
            }
        };
        let mut warnings = Vec::new();
        let mut root = Table::new();
        absorb(&mut root, &mut Vec::new(), user, &mut warnings);
        let mut config = from_absorbed(root, &mut warnings);
        config.normalize();
        settle(&mut config, rules_dir, &mut warnings);
        if warnings.iter().any(|warning| warning.key == "delete.mode") {
            config.delete.mode = DeleteMode::Trash;
        }
        let rejected = rejected_scope(&warnings);
        if !rejected.is_empty() {
            config.delete.confirm = true;
            warnings.push(ConfigWarning::note(
                "delete",
                format!(
                    "rejected settings may widen what gets removed ({}), so deletion asks for confirmation and `--yes` is refused until they are fixed",
                    rejected.join(", ")
                ),
            ));
        }
        if let Err(error) = config.validate() {
            let fallback = Self {
                delete: DeleteConfig::cautious(),
                ..Self::default()
            };
            warnings.push(ConfigWarning::new(
                "",
                format!("the settings do not work together ({error}), using the defaults"),
            ));
            return (fallback, warnings);
        }
        (config, warnings)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn keys(warnings: &[ConfigWarning]) -> Vec<&str> {
        warnings
            .iter()
            .map(|warning| warning.key.as_str())
            .collect()
    }

    #[test]
    fn a_table_that_cannot_deserialize_falls_back_to_cautious_deletion() {
        let root: Table = "scan = \"not a table\"".parse().expect("parses");
        let mut warnings = Vec::new();
        let config = from_absorbed(root, &mut warnings);
        assert_eq!(config.delete, DeleteConfig::cautious());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn valid_text_loads_exactly_like_the_strict_parser() {
        let text = include_str!("../../docs/config.example.toml");
        let strict = Config::parse(text, Path::new("example.toml")).expect("parses");
        assert_eq!(Config::parse_lenient(text), (strict, Vec::new()));
    }

    #[test]
    fn each_bad_setting_falls_back_on_its_own() {
        let text = r#"
            [apperance]
            motion = false

            [appearance]
            motion = false

            [scan]
            min_size = true
            max_depth = 4
            exclude = ["ok", "["]

            [detect]
            disabled_rules = ["js-dist", "nope"]
            categories = ["typo"]

            [toolchains]
            tools = ["nvm", "asdf"]

            [[rules]]
            name = "bad"
            pattern = "["
            category = "build"

            [[rules]]
            name = "good"
            pattern = "out"
            category = "build"
        "#;
        let (config, warnings) = Config::parse_lenient(text);
        let defaults = Config::default();
        assert!(!config.appearance.motion);
        assert_eq!(config.scan.max_depth, Some(4));
        assert_eq!(config.scan.min_size, defaults.scan.min_size);
        assert_eq!(config.scan.exclude, ["ok"]);
        assert_eq!(config.detect.disabled_rules, ["js-dist"]);
        assert_eq!(config.detect.categories, defaults.detect.categories);
        assert_eq!(config.toolchains.tools, [crate::toolchains::Tool::Nvm]);
        assert_eq!(config.rules.len(), 1);
        assert_eq!(config.rules[0].name, "good");
        assert_eq!(config.delete, defaults.delete);
        let mut keys = keys(&warnings);
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "apperance",
                "delete",
                "detect.categories[0]",
                "detect.disabled_rules",
                "rules.bad",
                "scan.exclude",
                "scan.min_size",
                "toolchains.tools[1]",
            ]
        );
    }

    #[test]
    fn bad_system_cleanup_settings_fall_back() {
        let text = "[system]\nescalate = \"root\"\npacman_keep = 0\njournal_keep = 0\n";
        assert!(Config::parse(text, Path::new("test.toml")).is_err());
        let (config, warnings) = Config::parse_lenient(text);
        let defaults = crate::system::SystemConfig::default();
        assert_eq!(config.system, defaults);
        let mut keys = keys(&warnings);
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "delete",
                "system.escalate",
                "system.journal_keep",
                "system.pacman_keep"
            ]
        );
    }

    #[test]
    fn a_rejected_delete_setting_makes_deletion_careful() {
        let (config, warnings) = Config::parse_lenient("[delete]\nmode = \"trsh\"\n");
        assert_eq!(config.delete.mode, DeleteMode::Trash);
        assert!(keys(&warnings).contains(&"delete.mode"));

        let text = "[delete]\nconfirm = \"yes\"\n";
        let (config, warnings) = Config::parse_lenient(text);
        assert!(config.delete.confirm);
        assert!(keys(&warnings).contains(&"delete.confirm"));

        let (config, warnings) = Config::parse_lenient("[delete\nconfirm = false\n");
        assert_eq!(config.delete, DeleteConfig::cautious());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].message.contains("line 1"), "{warnings:?}");
        assert_eq!(rejected_scope(&warnings), ["the config file"]);
    }

    #[test]
    fn a_rejected_scope_setting_or_unknown_section_blocks_unattended_removal() {
        let cases = [
            ("[scan]\nexclude = \"web\"\n", "`scan.exclude`"),
            ("[scan]\nroots = 3\n", "`scan.roots`"),
            (
                "[detect]\ndisabled_rules = [\"js-dsit\"]\n",
                "`detect.disabled_rules`",
            ),
            ("[git]\nkeep_branches = \"main\"\n", "`git.keep_branches`"),
            ("[delet]\nconfirm = false\n", "`delet`"),
        ];
        for (body, key) in cases {
            let text = format!("[delete]\nconfirm = false\n{body}");
            let (config, warnings) = Config::parse_lenient(&text);
            assert!(config.delete.confirm, "{text}");
            assert_eq!(rejected_scope(&warnings), [key], "{text}");
            assert!(
                warnings
                    .iter()
                    .any(|warning| warning.key == "delete" && warning.message.contains(key)),
                "{warnings:?}"
            );
        }

        let (config, warnings) =
            Config::parse_lenient("[delete]\nconfirm = false\n[appearance]\nmotion = \"no\"\n");
        assert!(!config.delete.confirm);
        assert!(rejected_scope(&warnings).is_empty(), "{warnings:?}");
    }

    #[test]
    fn oversized_size_threads_clamps_with_a_warning() {
        let (config, warnings) =
            Config::parse_lenient("[delete]\nconfirm = false\n[scan]\nsize_threads = 128\n");
        assert_eq!(config.scan.size_threads, MAX_SIZE_THREADS);
        assert_eq!(keys(&warnings), ["scan.size_threads"]);
        assert!(warnings[0].message.contains("128"), "{warnings:?}");
        assert!(
            warnings[0].message.contains(&MAX_SIZE_THREADS.to_string()),
            "{warnings:?}"
        );
        assert!(!config.delete.confirm);
        assert!(rejected_scope(&warnings).is_empty(), "{warnings:?}");

        let (at_cap, at_cap_warnings) =
            Config::parse_lenient(&format!("[scan]\nsize_threads = {MAX_SIZE_THREADS}\n"));
        assert_eq!(at_cap.scan.size_threads, MAX_SIZE_THREADS);
        assert!(at_cap_warnings.is_empty(), "{at_cap_warnings:?}");
    }

    #[test]
    fn a_zoom_out_of_range_falls_back_without_touching_deletion() {
        let (config, warnings) =
            Config::parse_lenient("[delete]\nconfirm = false\n[appearance]\nzoom = 400\n");
        assert_eq!(config.appearance.zoom, DEFAULT_ZOOM);
        assert_eq!(keys(&warnings), ["appearance.zoom"]);
        assert!(!config.delete.confirm);
        assert_eq!(
            Config::parse_lenient("[appearance]\nzoom = 120\n")
                .0
                .appearance
                .zoom,
            120
        );
    }

    #[test]
    fn protected_paths_keep_existing_directories_and_warn_on_invalid_entries() {
        let temp = tempfile::tempdir().expect("temp directory");
        let valid = temp.path().join("important");
        std::fs::create_dir(&valid).expect("protected directory");
        let missing = temp.path().join("missing");
        let text = format!(
            "[delete]\nprotected = [\"{}\", \"{}\"]",
            valid.display(),
            missing.display()
        );

        let (config, warnings) = Config::parse_lenient(&text);

        assert_eq!(config.delete.protected, [valid]);
        assert_eq!(keys(&warnings), ["delete.protected"]);
        assert!(warnings[0].message.contains("missing"));
    }
}
