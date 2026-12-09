use crate::SceneId;

#[derive(Default)]
pub struct SceneCycle {
    scene: SceneId,
    interval: u32,
    revision: u32,
    previous: u32,
    pending: u32,
}

impl SceneCycle {
    pub fn update(
        &mut self,
        scene: SceneId,
        interval: u32,
        revision: u32,
        onsets: u32,
    ) -> Option<SceneId> {
        if (self.scene, self.interval, self.revision) != (scene, interval, revision) {
            *self = Self {
                scene,
                interval,
                revision,
                previous: onsets,
                pending: 0,
            };
            return None;
        }
        let new_beats = onsets.wrapping_sub(std::mem::replace(&mut self.previous, onsets));
        if interval == 0 {
            return None;
        }
        self.pending += new_beats;
        if self.pending < interval {
            return None;
        }
        self.pending %= interval;
        self.scene = SceneId::ALL[(scene as usize + 1) % SceneId::ALL.len()];
        Some(self.scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_on_the_interval_and_restarts_after_manual_selection_or_source_change() {
        let mut cycle = SceneCycle::default();
        let first = SceneId::Singularity;
        assert_eq!(cycle.update(first, 8, 0, 12), None);
        assert_eq!(cycle.update(first, 8, 0, 19), None);
        assert_eq!(cycle.update(first, 8, 0, 20), Some(SceneId::Spectrum));

        let last = SceneId::FractalBloom;
        assert_eq!(cycle.update(last, 8, 0, 23), None);
        assert_eq!(cycle.update(last, 8, 1, 1), None);
        assert_eq!(cycle.update(last, 8, 1, 8), None);
        assert_eq!(cycle.update(last, 8, 1, 9), Some(first));
        assert_eq!(cycle.update(first, 0, 1, 17), None);
        assert_eq!(cycle.update(first, 0, 1, 24), None);
    }
}
