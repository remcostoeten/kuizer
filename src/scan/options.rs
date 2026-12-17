use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::detect::Category;
use crate::units::ByteSize;

/// Options applied to one user initiated project scan and its saved result.
///
/// @name ScanOptions
/// @description Captures which scan sections and artifact categories are enabled.
///
/// @example
/// let options = ScanOptions::from_config(&config);
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanOptions {
    pub categories: Vec<Category>,
    pub min_size: u64,
    pub max_depth: Option<usize>,
    #[serde(default = "enabled")]
    pub developer: bool,
    #[serde(default = "enabled")]
    pub artifacts: bool,
    pub caches: bool,
    #[serde(default = "enabled")]
    pub toolchains: bool,
    #[serde(default = "enabled")]
    pub docker: bool,
    #[serde(default = "enabled")]
    pub repos: bool,
    #[serde(default = "enabled")]
    pub trash: bool,
    #[serde(default = "enabled")]
    pub system: bool,
    #[serde(default = "enabled")]
    pub big: bool,
    #[serde(default = "enabled")]
    pub usage: bool,
    pub duplicates: bool,
    pub one_file_system: bool,
    #[serde(default = "enabled")]
    pub whole_disk: bool,
}

fn enabled() -> bool {
    true
}

impl ScanOptions {
    /// @name ScanOptions::from_config
    /// @description Builds the initial scan choices from the shared configuration.
    ///
    /// @example
    /// let options = ScanOptions::from_config(&config);
    pub fn from_config(config: &Config) -> Self {
        Self {
            categories: config.detect.categories.clone(),
            min_size: config.scan.min_size.0,
            max_depth: config.scan.max_depth,
            developer: config.developer.enabled,
            artifacts: config.developer.scans_artifacts(),
            caches: true,
            toolchains: config.developer.scans_toolchains(),
            docker: config.developer.scans_docker(),
            repos: config.developer.scans_repos(),
            trash: true,
            system: true,
            big: true,
            usage: true,
            duplicates: config.duplicates.enabled,
            one_file_system: config.scan.one_file_system,
            whole_disk: config.scan.whole_disk,
        }
    }

    /// @name ScanOptions::set_developer
    /// @description Enables or disables developer items (project artifacts, developer caches,
    /// toolchains, Docker/Podman and Git repositories) using the per-section flags from `config`.
    ///
    /// @example
    /// options.set_developer(true, &config);
    pub fn set_developer(&mut self, enabled: bool, config: &Config) {
        self.developer = enabled;
        self.artifacts = enabled && config.developer.artifacts;
        self.toolchains = enabled && config.developer.toolchains;
        self.docker = enabled && config.developer.docker;
        self.repos = enabled && config.developer.repos;
    }

    /// @name ScanOptions::with_developer
    /// @description Returns these options with developer items turned on or off.
    ///
    /// @example
    /// let options = ScanOptions::from_config(&config).with_developer(true);
    pub fn with_developer(mut self, enabled: bool) -> Self {
        self.developer = enabled;
        self.artifacts = enabled;
        self.toolchains = enabled;
        self.docker = enabled;
        self.repos = enabled;
        self
    }

    /// @name ScanOptions::scans_developer_caches
    /// @description Returns whether developer caches (`Group::Developer`) should be measured.
    ///
    /// @example
    /// let include_dev = options.scans_developer_caches(&config);
    pub const fn scans_developer_caches(&self, config: &Config) -> bool {
        self.developer && self.caches && config.developer.caches
    }

    /// @name ScanOptions::apply
    /// @description Returns the config with these per-scan overrides applied.
    ///
    /// @example
    /// let config = options.apply(&loaded.config);
    pub fn apply(&self, config: &Config) -> Config {
        let mut config = config.clone();
        config.developer.enabled = self.developer;
        config.detect.categories = self.categories.clone();
        config.scan.min_size = ByteSize(self.min_size);
        config.scan.max_depth = self.max_depth;
        config.scan.one_file_system = self.one_file_system;
        config.scan.whole_disk = self.whole_disk;
        config
    }

    /// @name ScanOptions::toggle_category
    /// @description Toggles one category while keeping at least one category enabled.
    ///
    /// @example
    /// options.toggle_category(Category::Cache);
    pub fn toggle_category(&mut self, category: Category) {
        if let Some(index) = self.categories.iter().position(|&item| item == category) {
            if self.categories.len() > 1 {
                self.categories.remove(index);
            }
        } else {
            self.categories.push(category);
            self.categories.sort();
        }
    }
}
