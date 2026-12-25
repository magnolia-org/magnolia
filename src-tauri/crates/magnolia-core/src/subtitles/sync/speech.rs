//! where in a video people speak.

use silero_vad_crs::SileroVad;

/// what the speech detection listens to, with one channel.
pub const SAMPLE_RATE: usize = 16_000;
const STEP_SAMPLES: usize = 512;
/// seconds that share one probability.
pub(super) const STEP: f64 = STEP_SAMPLES as f64 / SAMPLE_RATE as f64;

/// how likely someone speaks, for the parts of a video that were listened to so far.
#[derive(Default, Clone)]
pub struct Speech {
    /// one for each step from the start of the video, none where nobody listened yet
    steps: Vec<Option<f32>>,
}

impl Speech {
    /// listens to `samples`, which begin `start` seconds into the video.
    pub fn listen(&mut self, start: f64, samples: &[f32]) -> Result<(), String> {
        let mut detector = SileroVad::new().map_err(|e| e.to_string())?;
        let whole = samples.len() / STEP_SAMPLES * STEP_SAMPLES;
        let found = detector.forward_audio(&samples[..whole]).map_err(|e| e.to_string())?;
        self.add(start, &found);
        Ok(())
    }

    pub(super) fn add(&mut self, start: f64, probabilities: &[f32]) {
        let first = (start / STEP).round().max(0.0) as usize;
        let end = first + probabilities.len();
        if self.steps.len() < end {
            self.steps.resize(end, None);
        }
        for (step, probability) in self.steps[first..end].iter_mut().zip(probabilities) {
            *step = Some(*probability);
        }
    }

    /// the first time from `start` on, and before `end`, that nobody listened to yet.
    pub fn first_gap(&self, start: f64, end: f64) -> Option<f64> {
        let first = (start / STEP).ceil().max(0.0) as usize;
        let known = self.steps.iter().skip(first).take_while(|step| step.is_some()).count();
        let gap = (first + known) as f64 * STEP;
        (gap < end).then_some(gap)
    }

    /// seconds that were listened to.
    pub fn heard(&self) -> f64 {
        self.steps.iter().flatten().count() as f64 * STEP
    }

    pub(super) fn steps(&self) -> &[Option<f32>] {
        &self.steps
    }
}
