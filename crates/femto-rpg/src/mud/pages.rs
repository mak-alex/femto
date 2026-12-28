//! A v3 campaign keeps only the active location and, while necessary, one
//! conversation or map preview. V2 reuses its inline descriptions directly.
//! Look up a new page before committing a move, so a bad or missing record
//! cannot leave the player stranded at a location they cannot load again.
use super::*;
use world::{Section, Variant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    Room(usize),
    Npc(usize),
}

#[derive(Clone, Default, Debug)]
pub(super) struct Pages {
    here: Option<(usize, Arc<Section>)>,
    detail: Option<(Owner, Arc<Section>)>,
}

impl Owner {
    fn load(self, w: &World, m: &Metadata, pkg: &mut Package) -> Result<Arc<Section>> {
        let (key, entry) = match self {
            Self::Room(i) => (&w.rooms[i].id, &w.rooms[i].page),
            Self::Npc(i) => (&w.npcs[i].id, &w.npcs[i].page),
        };
        let entry = entry.as_ref().ok_or("Отсутствует страница мира")?;
        let npc = matches!(self, Self::Npc(_));
        let page: Section = serde_json::from_slice(&pkg.page(npc, key, entry.crc)?)?;
        if npc && !page.variants.is_empty()
            || !page.actions.iter().map(|a| &a.id).eq(&entry.actions)
        {
            return Err(format!("Страница {key} не совпадает с индексом").into());
        }
        w.check_section(m, &page.text, &page.variants, &page.actions)?;
        Ok(Arc::new(page))
    }
}

impl Pages {
    /// Editing tools eagerly check unvisited content. Normal play only
    /// validates the two sections it may need at a time.
    pub fn verify(w: &World, m: &Metadata, pkg: &mut Package) -> Result<()> {
        if m.format == 3 {
            for i in 0..w.rooms.len() {
                Owner::Room(i)
                    .load(w, m, pkg)
                    .map_err(|e| format!("Локация «{}»: {e}", w.rooms[i].title))?;
            }
            for i in 0..w.npcs.len() {
                Owner::Npc(i)
                    .load(w, m, pkg)
                    .map_err(|e| format!("Житель «{}»: {e}", w.npcs[i].name))?;
            }
        }
        Ok(())
    }

    fn detail_for(panel: Panel) -> Option<Owner> {
        match panel {
            Panel::Conversation(i) => Some(Owner::Npc(i)),
            Panel::Place(i) => Some(Owner::Room(i)),
            _ => None,
        }
    }
    /// A regular tab change, even after disconnecting the card, is free.
    pub fn needs_detail(&self, panel: Panel) -> bool {
        self.here.is_some()
            && Self::detail_for(panel)
                .is_some_and(|owner| self.detail.as_ref().is_none_or(|(old, _)| *old != owner))
    }
    pub fn prepare(
        &mut self,
        w: &World,
        m: &Metadata,
        pkg: &mut Package,
        room: usize,
        panel: Panel,
    ) -> Result<()> {
        if m.format != 3 {
            return Ok(());
        }
        if self.here.as_ref().is_none_or(|(i, _)| *i != room) {
            self.here = Some((room, Owner::Room(room).load(w, m, pkg)?));
            self.detail = None;
        }
        if let Some(owner) = Self::detail_for(panel)
            && self.needs_detail(panel)
        {
            self.detail = Some((owner, owner.load(w, m, pkg)?));
        }
        Ok(())
    }
    fn section(&self, owner: Owner) -> Option<&Section> {
        if let Some((i, page)) = &self.here
            && owner == Owner::Room(*i)
        {
            return Some(page);
        }
        self.detail
            .as_ref()
            .filter(|(key, _)| *key == owner)
            .map(|(_, page)| page.as_ref())
    }
    pub fn description<'a>(&'a self, w: &'a World, room: usize) -> (&'a str, &'a [Variant]) {
        if let Some(page) = self.section(Owner::Room(room)) {
            (&page.text, &page.variants)
        } else {
            (&w.rooms[room].text, &w.rooms[room].variants)
        }
    }
    pub fn npc_text<'a>(&'a self, w: &'a World, npc: usize) -> &'a str {
        self.section(Owner::Npc(npc))
            .map_or(&w.npcs[npc].text, |p| &p.text)
    }
    pub fn actions<'a>(&'a self, w: &'a World, room: usize, npc: Option<usize>) -> &'a [Action] {
        if let Some(page) = self.section(npc.map_or(Owner::Room(room), Owner::Npc)) {
            &page.actions
        } else if let Some(i) = npc {
            &w.npcs[i].actions
        } else {
            &w.rooms[room].actions
        }
    }
}
