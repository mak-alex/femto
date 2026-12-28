//! Offline authoring checks over the same validated pages and commands as
//! the reader. Never reads or writes a save, including when opened mid-game.
use super::*;
use crate::{Adventure, CampaignReport};
use std::collections::BTreeSet;

impl Adventure {
    /// Verify all records referenced by a campaign. Optional seeded walks
    /// exercise its rules but do not prove that a storyline is solvable.
    pub fn audit(&self, seed: u32, count: u32) -> Result<CampaignReport> {
        if count > 10000 {
            return Err("Лимит проверки — 10 000 партий".into());
        }
        let mut file = self.open()?;
        let meta = file.metadata()?;
        let crc = meta
            .world_crc
            .ok_or("Проверка требует мир версии 2 или 3")?;
        let world = World::decode(&file.world(crc)?, &meta)?;
        Pages::verify(&world, &meta, &mut file)?;
        let mut art = BTreeSet::from([&meta.cover]);
        art.extend(world.rooms.iter().filter_map(|r| r.art.as_ref()));
        art.extend(world.endings.iter().filter_map(|e| e.art.as_ref()));
        for name in art {
            file.image(name)?;
        }
        let mut report = CampaignReport {
            rooms: world.rooms.len(),
            actors: world.npcs.len(),
            actions: world.actions.len(),
            flags: world.flags.len(),
            walks: count,
            ..CampaignReport::default()
        };
        let mut visited = BTreeSet::new();
        for i in 0..count {
            let value = seed.wrapping_add(i.wrapping_mul(2654435761));
            let role = i as usize % meta.roles.len();
            let mut s = State::new(self, &meta, role, value)?;
            let p = Progress::create(&world, &meta, &mut s);
            let mut runtime = Runtime {
                world: world.clone(),
                pages: Pages::default(),
                panel: p.default_panel(),
                commands: vec![],
            };
            s.mud = Some(p);
            runtime
                .walk(self, &mut file, &meta, &mut s, &mut visited)
                .map_err(|e| {
                    format!(
                        "Зерно {value}, роль {}, ход {} ({}): {e}",
                        meta.roles[role].label, s.turn, s.scene
                    )
                })?;
            report.turns += usize::from(s.turn);
            if s.ending {
                *report.endings.entry(s.scene).or_default() += 1;
            }
        }
        report.reached = visited.len();
        Ok(report)
    }
}

impl Runtime {
    fn walk(
        &mut self,
        module: &Adventure,
        file: &mut Package,
        m: &Metadata,
        s: &mut State,
        visited: &mut BTreeSet<usize>,
    ) -> Result<()> {
        // The explorer never consumes randomness from the actual world.
        let mut chooser = s.seed ^ 0x91148e07;
        for step in 0..=96 {
            let p = s.progress();
            if !p.valid(&self.world, s) || !s.valid(module, m) {
                return Err("Некорректное состояние мира".into());
            }
            visited.insert(p.room);
            if s.ending || step == 96 {
                return Ok(());
            }
            s.roll = None;
            self.pages
                .prepare(&self.world, m, file, s.progress().room, self.panel)?;
            self.view(m, s, None);
            // Ignore pure inspection tabs: repeatedly going into a dossier and
            // back provides poor coverage. Prefer commands that can cost time.
            let available: Vec<_> = self
                .commands
                .iter()
                .flatten()
                .filter(|cmd| match cmd {
                    Command::Open(
                        Panel::Main(Menu::Travel) | Panel::Inspect(_) | Panel::Conversation(_),
                    ) => true,
                    Command::Open(Panel::Tactics(_)) => s.progress().battle.is_some(),
                    Command::Open(_) => false,
                    _ => true,
                })
                .copied()
                .collect();
            if available.is_empty() {
                let root = s.progress().default_panel();
                if self.panel == root {
                    return Err("Нет доступных команд".into());
                }
                self.panel = root;
                continue;
            }
            chooser = chooser.wrapping_mul(1664525).wrapping_add(1013904223);
            let command = available[((u64::from(chooser) * available.len() as u64) >> 32) as usize];
            if let Command::Open(next) = command {
                self.panel = next;
            } else {
                let mut p = s.mud.take().unwrap();
                self.panel = p.act(&self.world, m, s, command, &self.pages)?;
                s.mud = Some(p);
            }
        }
        Ok(())
    }
}
