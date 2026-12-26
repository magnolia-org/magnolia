//! whether the display a wayland surface is on shows hdr.

use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, QueueHandle, WEnum};
use wayland_protocols::wp::color_management::v1::client::{
    wp_color_management_surface_feedback_v1::{Event as FeedbackEvent, WpColorManagementSurfaceFeedbackV1},
    wp_color_manager_v1::{Event as ManagerEvent, Feature, TransferFunction, WpColorManagerV1},
    wp_image_description_info_v1::{Event as InfoEvent, WpImageDescriptionInfoV1},
    wp_image_description_v1::{Event as DescriptionEvent, WpImageDescriptionV1},
};

use super::surface::State;

/// brighter than the white of normal content by at least this much.
const HDR_HEADROOM: f64 = 1.1;

/// what the compositor says about the display, collected until it is done.
#[derive(Default)]
pub struct DisplayColors {
    parametric: bool,
    feedback: Option<WpColorManagementSurfaceFeedbackV1>,
    pq: bool,
    reference_white: f64,
    peak: f64,
}

impl DisplayColors {
    pub fn follow(&mut self, manager: &WpColorManagerV1, surface: &WlSurface, queue: &QueueHandle<State>) {
        self.feedback = Some(manager.get_surface_feedback(surface, queue, ()));
    }

    /// asks for the colors of the display the surface is on right now.
    pub fn ask(&self, queue: &QueueHandle<State>) {
        if let (Some(feedback), true) = (&self.feedback, self.parametric) {
            feedback.get_preferred_parametric(queue, ());
        }
    }

    fn are_hdr(&self) -> bool {
        self.pq || (self.reference_white > 0.0 && self.peak > self.reference_white * HDR_HEADROOM)
    }
}

impl Drop for DisplayColors {
    fn drop(&mut self) {
        if let Some(feedback) = &self.feedback {
            feedback.destroy();
        }
    }
}

impl Dispatch<WpColorManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpColorManagerV1,
        event: ManagerEvent,
        _: &(),
        _: &wayland_client::Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ManagerEvent::SupportedFeature { feature: WEnum::Value(Feature::Parametric) } = event {
            state.colors.parametric = true;
        }
    }
}

impl Dispatch<WpColorManagementSurfaceFeedbackV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpColorManagementSurfaceFeedbackV1,
        event: FeedbackEvent,
        _: &(),
        _: &wayland_client::Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let FeedbackEvent::PreferredChanged { .. } = event {
            state.colors.ask(queue);
        }
    }
}

impl Dispatch<WpImageDescriptionV1, ()> for State {
    fn event(
        state: &mut Self,
        description: &WpImageDescriptionV1,
        event: DescriptionEvent,
        _: &(),
        _: &wayland_client::Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let DescriptionEvent::Ready { .. } = event {
            (state.colors.pq, state.colors.reference_white, state.colors.peak) = (false, 0.0, 0.0);
            description.get_information(queue, ());
        }
        description.destroy();
    }
}

impl Dispatch<WpImageDescriptionInfoV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpImageDescriptionInfoV1,
        event: InfoEvent,
        _: &(),
        _: &wayland_client::Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            InfoEvent::TfNamed { tf } => state.colors.pq = tf == WEnum::Value(TransferFunction::St2084Pq),
            InfoEvent::Luminances { reference_lum, .. } => state.colors.reference_white = reference_lum.into(),
            InfoEvent::TargetLuminance { max_lum, .. } => state.colors.peak = max_lum.into(),
            InfoEvent::Done => state.show_hdr(state.colors.are_hdr()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors(pq: bool, reference_white: f64, peak: f64) -> DisplayColors {
        DisplayColors { parametric: true, feedback: None, pq, reference_white, peak }
    }

    #[test]
    fn knows_hdr_displays() {
        assert!(colors(true, 203.0, 0.0).are_hdr());
        assert!(colors(false, 203.0, 800.0).are_hdr());
        assert!(!colors(false, 80.0, 80.0).are_hdr());
        assert!(!colors(false, 0.0, 0.0).are_hdr());
    }
}
