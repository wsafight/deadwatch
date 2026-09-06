use crate::game::{Arsenal, PlayerBuild, UpgradeKind, WeaponCatalog};

pub(super) fn title(choice: &UpgradeKind, build: &PlayerBuild, catalog: &WeaponCatalog) -> String {
    match choice {
        UpgradeKind::Passive(id) => build.catalog().upgrade(id.as_str()).map(|u| u.name.clone()),
        UpgradeKind::Weapon(id) => catalog.find(id.as_str()).map(|(_, w)| w.name.clone()),
    }
    .unwrap_or_default()
}
pub(super) fn effect(
    choice: &UpgradeKind,
    build: &PlayerBuild,
    catalog: &WeaponCatalog,
    arsenal: &Arsenal,
) -> String {
    match choice {
        UpgradeKind::Passive(id) => build
            .catalog()
            .upgrade(id.as_str())
            .map(|u| u.description.clone())
            .unwrap_or_default(),
        UpgradeKind::Weapon(id) => {
            let Some((_, weapon)) = catalog.find(id.as_str()) else {
                return String::new();
            };
            let current = arsenal.level(weapon);
            let next = (current + 1).min(weapon.levels.len() as u32);
            let Some(stats) = weapon.levels.get(next.saturating_sub(1) as usize) else {
                return String::new();
            };
            let action = if current == 0 {
                "UNLOCK".into()
            } else {
                format!("LEVEL {next}")
            };
            format!(
                "{action}\nDMG {:.0}   COUNT {}\nCOOLDOWN {:.2}s{}",
                stats.damage,
                stats.count,
                stats.cooldown,
                weapon
                    .evolution
                    .as_ref()
                    .map_or_else(String::new, |e| format!("\nMAX + {} {}", e.passive, e.rank))
            )
        }
    }
}
