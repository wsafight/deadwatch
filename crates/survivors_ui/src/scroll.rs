//! Mouse-wheel scrolling for Bevy `OverflowAxis::Scroll` UI panels.

use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    picking::hover::HoverMap,
    prelude::*,
};
use std::collections::HashSet;

pub fn scroll_panels(
    mut wheel: MessageReader<MouseWheel>,
    hover: Res<HoverMap>,
    parents: Query<&ChildOf>,
    mut nodes: Query<(&Node, &ComputedNode, &mut ScrollPosition)>,
) {
    for event in wheel.read() {
        let delta = -event.y
            * if event.unit == MouseScrollUnit::Line {
                24.0
            } else {
                1.0
            };
        let mut handled = HashSet::new();
        for pointer in hover.values() {
            for &hovered in pointer.keys() {
                let mut entity = hovered;
                for _ in 0..32 {
                    if let Ok((node, computed, mut position)) = nodes.get_mut(entity)
                        && node.overflow.y == OverflowAxis::Scroll
                    {
                        let limit = ((computed.content_size().y - computed.size().y)
                            * computed.inverse_scale_factor())
                        .max(0.0);
                        if handled.insert(entity) {
                            position.0.y = (position.0.y + delta).clamp(0.0, limit);
                        }
                        break;
                    }
                    let Ok(parent) = parents.get(entity) else {
                        break;
                    };
                    entity = parent.parent();
                }
            }
        }
    }
}
