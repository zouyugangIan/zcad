//! One-shot pick list for an exact viewport and command prompt. The list
//! retains no geometry. Committing a choice repeats the precise hit test.
use crate::{
    CadRuntime, CommandOutcome, EntityId, Result, RuntimeError, doc, entity_id, geom, handle,
};
use cadcraft_engine::View;
use serde_json::{Value, json};

const LIST_LIMIT: usize = 128;

pub struct PickList {
    uid: u64,
    revision: u64,
    view: View,
    viewport: (f64, f64),
    space: doc::Space,
    active: Option<doc::Handle>,
    prompt: String,
    point: geom::Vec2,
    aperture: f64,
    ids: Vec<EntityId>,
}

impl CadRuntime {
    pub fn cycling_mode(&self) -> u8 {
        let st = &self.session.settings;
        if st.selection_cycling {
            st.selection_cycling_display
        } else {
            0
        }
    }

    fn cycle_query(
        &self,
        screen: geom::Vec2,
        limit: usize,
    ) -> Result<Option<(geom::Vec2, f64, Vec<EntityId>)>> {
        if !self.session.click_picks() || !screen.is_finite() {
            return Ok(None);
        }
        let point = self.screen_to_world(screen)?;
        let aperture = self.session.pixel_size()
            * if self.is_active() {
                self.session.settings.pickbox.max(1.) * 1.5
            } else {
                10.
            };
        let ids = self.pick_limit(point, aperture, limit);
        Ok((ids.len() > 1).then_some((point, aperture, ids)))
    }

    pub fn overlap_at(&self, screen: geom::Vec2) -> bool {
        self.cycling_mode() > 0 && matches!(self.cycle_query(screen, 2), Ok(Some(_)))
    }

    pub fn pick_list(&self, screen: geom::Vec2) -> Result<Option<(PickList, Value)>> {
        let Some((point, aperture, mut ids)) = self.cycle_query(screen, LIST_LIMIT + 1)? else {
            return Ok(None);
        };
        let truncated = ids.len() > LIST_LIMIT;
        ids.truncate(LIST_LIMIT);
        let st = self.session.state()?;
        let mut choices = Vec::with_capacity(ids.len());
        for id in &ids {
            let h = handle(*id).ok_or_else(stale)?;
            let e = st.doc.entity(h).ok_or_else(stale)?;
            choices.push(
                json!({"id":id.to_string(),"handle":h.hex(),"kind":e.kind.type_name(),
                "layer":e.common.layer,"selected":st.selection.contains(&h)}),
            );
        }
        let list = PickList {
            uid: st.uid,
            revision: self.revision(),
            view: st.view(),
            viewport: self.session.viewport_px,
            space: self.display_space(),
            active: self.active_viewport(),
            prompt: self.prompt(),
            point,
            aperture,
            ids,
        };
        Ok(Some((
            list,
            json!({"choices":choices,"truncated":truncated}),
        )))
    }

    // Idle choices use the same Replace/Add/Toggle transaction as an
    // ordinary host click. A command receives its own Pick input instead.
    pub fn choose_pick(
        &mut self,
        list: PickList,
        id: EntityId,
        shift: bool,
    ) -> Result<Option<CommandOutcome>> {
        let st = self.session.state()?;
        if list.uid != st.uid
            || list.revision != self.revision()
            || list.space != self.display_space()
            || list.active != self.active_viewport()
            || list.view != st.view()
            || list.viewport != self.session.viewport_px
            || list.prompt != self.prompt()
            || !self.session.click_picks()
            || !list.ids.contains(&id)
            || self.pick_limit(list.point, list.aperture, LIST_LIMIT) != list.ids
        {
            return Err(stale());
        }
        if !self.is_active() {
            return Ok(None);
        }
        let h = handle(id).ok_or_else(stale)?;
        self.apply(false, |s| {
            s.shift_down = shift;
            s.cursor = list.point;
            s.pick_cycled(h, shift)?;
            Ok(json!({"picked":entity_id(h).to_string()}))
        })
        .map(Some)
    }
}

fn stale() -> RuntimeError {
    RuntimeError::Invalid("The drawing or view changed. Pick the object again.".into())
}
