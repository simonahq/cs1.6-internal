//! Entity list container for local/offline HUD and analytics.

use crate::sdk::vector::Vec3;

#[derive(Debug, Default, Clone)]
pub struct EntityInfo {
    pub index: i32,
    pub alive: bool,
    pub team: i32,
    pub health: i32,
    pub origin: Vec3,
    pub velocity: Vec3,
}

#[derive(Debug, Default, Clone)]
pub struct EntityList {
    pub local_index: i32,
    pub entities: Vec<EntityInfo>,
}

impl EntityList {
    pub fn new() -> Self {
        Self {
            local_index: -1,
            entities: Vec::with_capacity(64),
        }
    }

    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.entities.clear();
    }

    #[allow(dead_code)]
    pub fn push(&mut self, entity: EntityInfo) {
        self.entities.push(entity);
    }

    #[allow(dead_code)]
    pub fn local_player(&self) -> Option<&EntityInfo> {
        self.entities.iter().find(|e| e.index == self.local_index)
    }
}
