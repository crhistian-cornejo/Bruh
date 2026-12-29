//! The doors of the two sides to what lives elsewhere.
use crate::room::Room;
use gpui::*;

impl Room {
    pub fn check_flow(&mut self, cx: &mut Context<Room>) { crate::canvas::check_flow(self, cx) }
    pub fn refresh_connectors(&mut self, cx: &mut Context<Room>) { self.desk.connections.refresh(true); crate::clients::load_skills(self, true, cx); cx.notify(); }
}
