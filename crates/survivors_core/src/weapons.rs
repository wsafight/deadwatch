/// A bounded loadout with one entry per weapon ID. Scheduling belongs to the host game.
#[derive(Debug)]
pub struct WeaponSlots<K> {
    capacity: usize,
    entries: Vec<WeaponSlot<K>>,
}

#[derive(Debug)]
pub struct WeaponSlot<K> {
    id: K,
    level: u32,
    cooldown: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponSlotError {
    Full,
    MaxLevel,
    InvalidLevelLimit,
}

impl<K: PartialEq> WeaponSlots<K> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: Vec::with_capacity(capacity),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn entries(&self) -> &[WeaponSlot<K>] {
        &self.entries
    }

    pub fn entries_mut(&mut self) -> &mut [WeaponSlot<K>] {
        &mut self.entries
    }

    pub fn get(&self, id: &K) -> Option<&WeaponSlot<K>> {
        self.entries.iter().find(|slot| &slot.id == id)
    }

    pub fn can_upgrade(&self, id: &K, max_level: u32) -> bool {
        max_level > 0
            && self
                .get(id)
                .map_or(self.entries.len() < self.capacity, |slot| {
                    slot.level < max_level
                })
    }

    /// Equips a new ID at level one or upgrades an owned ID without consuming another slot.
    pub fn equip_or_upgrade(&mut self, id: K, max_level: u32) -> Result<u32, WeaponSlotError> {
        if max_level == 0 {
            return Err(WeaponSlotError::InvalidLevelLimit);
        }
        if let Some(slot) = self.entries.iter_mut().find(|slot| slot.id == id) {
            if slot.level >= max_level {
                return Err(WeaponSlotError::MaxLevel);
            }
            slot.level += 1;
            return Ok(slot.level);
        }
        if self.entries.len() >= self.capacity {
            return Err(WeaponSlotError::Full);
        }
        self.entries.push(WeaponSlot {
            id,
            level: 1,
            cooldown: 0.0,
        });
        Ok(1)
    }
}

impl<K> WeaponSlot<K> {
    pub fn id(&self) -> &K {
        &self.id
    }
    pub fn level(&self) -> u32 {
        self.level
    }
    pub fn cooldown(&self) -> f32 {
        self.cooldown
    }

    pub fn tick(&mut self, delta: f32) {
        if delta.is_finite() && delta > 0.0 {
            self.cooldown = (self.cooldown - delta).max(0.0);
        }
    }

    pub fn trigger(&mut self, interval: f32) {
        if interval.is_finite() && interval >= 0.0 {
            self.cooldown = interval;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_upgrade_is_capped() {
        let mut slots = WeaponSlots::new(1);
        for _ in 0..8 {
            let _ = slots.equip_or_upgrade("blades", 4);
        }
        assert_eq!(slots.get(&"blades").unwrap().level(), 4);
        assert!(!slots.can_upgrade(&"blades", 4));
    }

    #[test]
    fn cooldowns_ignore_invalid_time_and_do_not_lock_a_weapon_forever() {
        let mut slots = WeaponSlots::new(1);
        slots.equip_or_upgrade("pistol", 4).unwrap();
        let slot = &mut slots.entries_mut()[0];
        slot.trigger(1.0);
        for value in [f32::NAN, f32::INFINITY, -1.0] {
            slot.tick(value);
            slot.trigger(value);
            assert_eq!(slot.cooldown(), 1.0);
        }
        slot.tick(0.25);
        assert_eq!(slot.cooldown(), 0.75);
        slot.tick(2.0);
        assert_eq!(slot.cooldown(), 0.0);
    }

    #[test]
    fn full_slots_and_invalid_levels_do_not_mutate_the_loadout() {
        let mut slots = WeaponSlots::new(1);
        assert_eq!(
            slots.equip_or_upgrade("pistol", 0),
            Err(WeaponSlotError::InvalidLevelLimit)
        );
        slots.equip_or_upgrade("pistol", 2).unwrap();
        assert_eq!(
            slots.equip_or_upgrade("other", 4),
            Err(WeaponSlotError::Full)
        );
        assert_eq!(slots.equip_or_upgrade("pistol", 2), Ok(2));
        assert_eq!(slots.entries().len(), 1);
    }
}
