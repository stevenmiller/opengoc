// SPDX-License-Identifier: GPL-3.0-or-later
use crate::overlay::{HostEvent, Mod, Request, Settings};
use crate::registry::SettingSpec;

pub const SETTINGS: [SettingSpec; 1] = [SettingSpec {
    key: "generations",
    label: "backup copies",
    values: &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"],
    default: 2,
}];

#[derive(Default)]
pub struct SaveBackup {
    generations: u8,
}

impl Mod for SaveBackup {
    fn init(&mut self, settings: &Settings) {
        self.generations = settings
            .get("generations")
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|v| (1..=10).contains(v))
            .unwrap_or(3);
    }

    fn event(&mut self, event: HostEvent) -> Option<Request> {
        match event {
            HostEvent::BeforeSave => Some(Request::BackupPreviousSave {
                generations: self.generations,
            }),
        }
    }
}

impl SaveBackup {
    pub fn new_boxed() -> Box<dyn Mod> {
        Box::new(Self::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_only_emits_backup_requests_when_the_mod_is_enabled() {
        let registry = crate::default_registry();
        let mut disabled = crate::Manager::new(registry.clone(), crate::Profile::vanilla(), None);
        assert!(disabled.event(HostEvent::BeforeSave).is_empty());

        let mut profile = crate::Profile::vanilla().renamed("backup-test");
        profile.set_enabled("savebackup", true);
        profile.set_setting("savebackup", "generations", "4");
        let mut enabled = crate::Manager::new(registry, profile, None);
        assert_eq!(
            enabled.event(HostEvent::BeforeSave),
            vec![Request::BackupPreviousSave { generations: 4 }]
        );
    }

    #[test]
    fn disabled_default_setting_and_profile_override() {
        let mut m = SaveBackup::default();
        m.init(&Settings::new());
        assert_eq!(
            m.event(HostEvent::BeforeSave),
            Some(Request::BackupPreviousSave { generations: 3 })
        );
        let mut s = Settings::new();
        s.insert("generations".into(), "5".into());
        m.init(&s);
        assert_eq!(
            m.event(HostEvent::BeforeSave),
            Some(Request::BackupPreviousSave { generations: 5 })
        );
        s.insert("generations".into(), "99".into());
        m.init(&s);
        assert_eq!(
            m.event(HostEvent::BeforeSave),
            Some(Request::BackupPreviousSave { generations: 3 })
        );
    }
}
